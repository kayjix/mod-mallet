//! The link to a running Vortex: asking it to do something.
//!
//! Mod Mallet does not edit Vortex's data (ADR 0005). To have Vortex act,
//! it writes a request into a folder that a small Vortex extension watches
//! (`integrations/vortex-extension`). The extension carries the request out
//! with the calls Vortex's own menus make and writes a reply.
//!
//! The folder holds three things:
//!
//! ```text
//! status.json            written by the extension every few seconds
//! requests/<id>.json     written here
//! results/<id>.json      written by the extension
//! ```
//!
//! A folder was chosen over a network port or a pipe because it needs no
//! permission, cannot be reached from outside the machine, and can be
//! inspected with a file manager when something does not work. The format
//! is versioned by [`PROTOCOL`].
//!
//! [`install_extension`] puts the extension into Vortex's plugin folder.
//! The extension's files are compiled into Mod Mallet, so the two always
//! speak the same protocol.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mallet_core::OptionToTick;
use serde::{Deserialize, Serialize};

/// Version of the request and reply format.
pub const PROTOCOL: u32 = 1;

/// The folder of the extension inside Vortex's plugin folder.
pub const EXTENSION_FOLDER: &str = "mod-mallet-link";

const EXTENSION_INDEX: &str = include_str!("../../../integrations/vortex-extension/index.js");
const EXTENSION_INFO: &str = include_str!("../../../integrations/vortex-extension/info.json");

/// The extension counts as running if it reported in within this time. It
/// reports every five seconds.
const ALIVE_WITHIN: Duration = Duration::from_secs(15);

/// A reply that has lain in `results/` this long is nobody's any more
/// (the request that asked for it gave up long ago) and is removed when
/// the next request is made.
const STALE_REPLY: Duration = Duration::from_secs(600);

/// The longest a request waits for its reply, whatever the caller asks
/// for. Kept well below [`STALE_REPLY`], so that clearing old replies can
/// never take the reply of a request another process still waits for.
const MAX_WAIT: Duration = Duration::from_secs(300);
const _: () = assert!(MAX_WAIT.as_secs() * 2 <= STALE_REPLY.as_secs());

/// How often the reply is looked for while waiting.
const POLL_EVERY: Duration = Duration::from_millis(100);

/// How many files one request for file overrides may name (extension
/// 0.11.0; ADR 0115).
pub const MAX_OVERRIDE_FILES: usize = 2000;

/// Why Vortex could not be asked.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// The extension has not reported in recently: Vortex is closed, or the
    /// extension is not loaded.
    #[error("Vortex is not running, or the Mod Mallet link in it is not loaded")]
    NotRunning,
    /// No reply arrived in time.
    #[error("Vortex did not answer in time")]
    NoAnswer,
    /// A file of the shared folder could not be read or written.
    #[error("the folder shared with Vortex could not be used: {0}")]
    Io(#[from] std::io::Error),
    /// The reply was not understood.
    #[error("Vortex's answer could not be read: {0}")]
    InvalidReply(#[from] serde_json::Error),
    /// The extension running in Vortex is too old for the request. Nothing
    /// was sent.
    #[error("the Mod Mallet link running in Vortex is too old for this request")]
    ExtensionTooOld,
    /// The request names more files than one request may. Nothing was
    /// sent.
    #[error("the request names too many files for one request")]
    TooManyFiles,
}

/// What the extension said about a request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Reply {
    /// Whether the request was carried out.
    #[serde(default)]
    pub ok: bool,
    /// What happened, as one of the extension's fixed words. Carried out or
    /// begun: `started` (the installer is open), `installing` (an archive
    /// is being installed), `applied`, `deploying`. Not carried out:
    /// `unknown-mod`, `archive-missing`, `not-allowed` (the request
    /// names something the extension does not touch), `wrong-game`,
    /// `unsupported` (protocol or action unknown to it), `expired` (Mod
    /// Mallet had given up on it already) or `failed` (with a detail).
    #[serde(default)]
    pub code: String,
    /// Further detail, if any.
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request<'a> {
    protocol: u32,
    id: &'a str,
    action: &'a str,
    game: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mod_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plugin: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    after: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deploy: Option<bool>,
    #[serde(skip_serializing_if = "<[TickRequest<'a>]>::is_empty")]
    tick: Vec<TickRequest<'a>>,
    #[serde(skip_serializing_if = "<[TickRequest<'a>]>::is_empty")]
    untick: Vec<TickRequest<'a>>,
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    files: &'a [&'a str],
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    leave_out: &'a [&'a str],
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    provide: &'a [&'a str],
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    plugins: &'a [&'a str],
    #[serde(skip_serializing_if = "<[&str]>::is_empty")]
    except: &'a [&'a str],
    #[serde(skip_serializing_if = "Option::is_none")]
    enable: Option<bool>,
    created_at: u64,
}

/// An option of a mod's installer that the extension ticks in advance
/// when it reinstalls the mod.
#[derive(Serialize)]
struct TickRequest<'a> {
    step: &'a str,
    group: &'a str,
    option: &'a str,
    index: u32,
}

impl<'a> TickRequest<'a> {
    fn of(option: &'a OptionToTick) -> Self {
        Self {
            step: &option.step,
            group: &option.group,
            option: &option.option,
            index: option.index,
        }
    }
}

/// What a request names besides its action and game.
#[derive(Default)]
struct Subject<'a> {
    mod_id: Option<&'a str>,
    path: Option<&'a str>,
    plugin: Option<&'a str>,
    after: Option<&'a str>,
    enabled: Option<bool>,
    deploy: Option<bool>,
    tick: &'a [OptionToTick],
    untick: &'a [OptionToTick],
    files: &'a [&'a str],
    leave_out: &'a [&'a str],
    provide: &'a [&'a str],
    plugins: &'a [&'a str],
    except: &'a [&'a str],
    enable: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    #[serde(default)]
    extension_version: String,
    #[serde(default)]
    heartbeat_at: u64,
    #[serde(default)]
    started_at: u64,
    #[serde(default)]
    deploying: bool,
}

/// The folder shared with the Vortex extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    dir: PathBuf,
}

impl Link {
    /// Uses `dir` as the shared folder. The extension looks in
    /// `%LOCALAPPDATA%\mod-mallet\vortex-bridge`.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The version of the extension if it is running in Vortex right now.
    pub fn running_extension(&self) -> Option<String> {
        let text = std::fs::read_to_string(self.dir.join("status.json")).ok()?;
        let status: Status = serde_json::from_str(&text).ok()?;
        let age = now_ms().saturating_sub(status.heartbeat_at);
        (u128::from(age) <= ALIVE_WITHIN.as_millis()).then_some(status.extension_version)
    }

    /// The extension running in Vortex right now, with the time it started,
    /// or `None` if none answers.
    pub fn running(&self) -> Option<RunningExtension> {
        let text = std::fs::read_to_string(self.dir.join("status.json")).ok()?;
        let status: Status = serde_json::from_str(&text).ok()?;
        let age = now_ms().saturating_sub(status.heartbeat_at);
        (u128::from(age) <= ALIVE_WITHIN.as_millis()).then_some(RunningExtension {
            version: status.extension_version,
            started_at_ms: (status.started_at > 0).then_some(status.started_at),
        })
    }

    /// Whether Vortex says it is deploying right now (extension 0.13.0 and
    /// later; an older one never says so). A report that is not fresh is
    /// from a Vortex that has been closed and does not count.
    pub fn deploying(&self) -> bool {
        let Ok(text) = std::fs::read_to_string(self.dir.join("status.json")) else {
            return false;
        };
        let Ok(status) = serde_json::from_str::<Status>(&text) else {
            return false;
        };
        let age = now_ms().saturating_sub(status.heartbeat_at);
        status.deploying && u128::from(age) <= ALIVE_WITHIN.as_millis()
    }

    /// Asks Vortex to reinstall the mod `mod_id` of `game`, and waits up to
    /// `timeout` for the reply.
    ///
    /// `mod_id` is the mod's folder in Vortex's staging directory. The
    /// installer options in `tick` are ticked in advance, on top of the
    /// choices made last time, and those in `untick` are left out of them.
    /// An older extension ignores both without saying so (`tick` since
    /// 0.6.0, `untick` since 0.10.0); ask [`reinstall_understood`] first.
    /// A reply of `started` means Vortex has opened the mod's installer;
    /// what the user does there is not waited for.
    pub fn reinstall_mod(
        &self,
        game: &str,
        mod_id: &str,
        tick: &[OptionToTick],
        untick: &[OptionToTick],
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            mod_id: Some(mod_id),
            tick,
            untick,
            ..Subject::default()
        };
        self.ask("reinstall-mod", game, &subject, timeout)
    }

    /// Removes replies in `results/` that nobody waits for any more: those
    /// of requests that gave up before the extension answered. Only old
    /// ones are touched, so a request being waited for on another thread
    /// keeps its reply.
    fn remove_stale_replies(&self) {
        let Ok(entries) = std::fs::read_dir(self.dir.join("results")) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age >= STALE_REPLY);
            if old
                && path
                    .extension()
                    .is_some_and(|extension| extension == "json")
            {
                let _ = std::fs::remove_file(&path);
            }
        }
    }

    /// The folder in which Mod Mallet puts the archives it asks Vortex to
    /// install. The extension installs nothing from anywhere else.
    pub fn patches_dir(&self) -> PathBuf {
        self.dir
            .parent()
            .map_or_else(|| self.dir.join("patches"), |parent| parent.join("patches"))
    }

    /// Asks Vortex to install the archive at `path` as a mod, as if it had
    /// been dropped onto Vortex, and waits up to `timeout` for the reply.
    /// The archive has to lie in [`Link::patches_dir`]. With `switch_on`,
    /// the extension switches the mod on once it is installed, deploys and
    /// switches on the plugins named there, Mod Mallet's own only (since
    /// extension 0.12.0, ADR 0116; an older one installs and ignores it).
    pub fn install_archive(
        &self,
        game: &str,
        path: &Path,
        switch_on: Option<&[&str]>,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        self.install_archive_observed(game, path, switch_on, timeout, &|| {})
    }

    /// As [`Link::install_archive`], and calls `on_sent` once the request lies
    /// in the shared folder, from when on Vortex has it and the wait is for
    /// its answer.
    pub fn install_archive_observed(
        &self,
        game: &str,
        path: &Path,
        switch_on: Option<&[&str]>,
        timeout: Duration,
        on_sent: &dyn Fn(),
    ) -> Result<Reply, LinkError> {
        let path = path.to_string_lossy();
        let subject = Subject {
            path: Some(&path),
            enable: switch_on.map(|_| true),
            plugins: switch_on.unwrap_or_default(),
            ..Subject::default()
        };
        self.ask_observed("install-archive", game, &subject, timeout, on_sent)
    }

    /// Asks Vortex to keep Mod Mallet's own `plugins` after every other
    /// plugin switched on but `except`, through rules in its plugin list,
    /// and to sort (ADR 0116). Since extension 0.12.0.
    pub fn load_last(
        &self,
        game: &str,
        plugins: &[&str],
        except: &[&str],
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            plugins,
            except,
            ..Subject::default()
        };
        self.ask("load-last", game, &subject, timeout)
    }

    /// Asks Vortex to take back every rule that keeps Mod Mallet's own
    /// `plugins` after others, and to sort. Since extension 0.12.0.
    pub fn stop_load_last(
        &self,
        game: &str,
        plugins: &[&str],
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            plugins,
            ..Subject::default()
        };
        self.ask("stop-load-last", game, &subject, timeout)
    }

    /// Asks Vortex to take back the rule that loads `plugin` after
    /// `after`, and to sort. Since extension 0.12.0.
    pub fn remove_load_after(
        &self,
        game: &str,
        plugin: &str,
        after: &str,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            plugin: Some(plugin),
            after: Some(after),
            ..Subject::default()
        };
        self.ask("remove-load-after", game, &subject, timeout)
    }

    /// Asks Vortex to sort the plugins, as its own "Sort now" does with
    /// LOOT (ADR 0116). Since extension 0.12.0.
    pub fn sort_plugins(&self, game: &str, timeout: Duration) -> Result<Reply, LinkError> {
        self.ask("sort-plugins", game, &Subject::default(), timeout)
    }

    /// Asks Vortex to load `plugin` after `after`, through a rule in its
    /// plugin list, and to sort the plugins again. The rule stays visible
    /// and removable in Vortex.
    pub fn load_after(
        &self,
        game: &str,
        plugin: &str,
        after: &str,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            plugin: Some(plugin),
            after: Some(after),
            ..Subject::default()
        };
        self.ask("load-after", game, &subject, timeout)
    }

    /// Asks Vortex to switch the mod `mod_id` on or off in the profile in
    /// use.
    pub fn set_mod_enabled(
        &self,
        game: &str,
        mod_id: &str,
        enabled: bool,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            mod_id: Some(mod_id),
            enabled: Some(enabled),
            ..Subject::default()
        };
        self.ask("set-mod-enabled", game, &subject, timeout)
    }

    /// Asks Vortex to switch `plugins` on or off in its plugin list, which
    /// holds every plugin in the game's Data folder, also those it did not
    /// install, and then to show the list narrowed to the first of them
    /// (ADR 0073). Since extension 0.9.0.
    pub fn set_plugins_enabled(
        &self,
        game: &str,
        plugins: &[&str],
        enabled: bool,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let subject = Subject {
            plugins,
            enabled: Some(enabled),
            ..Subject::default()
        };
        self.ask("set-plugins-enabled", game, &subject, timeout)
    }

    /// Asks Vortex to list Mod Mallet among the tools of `game` on its
    /// dashboard (`add`), or to take it off the list again (ADR 0063).
    pub fn mallet_tool(
        &self,
        game: &str,
        add: bool,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        let action = if add {
            "add-to-tools"
        } else {
            "remove-from-tools"
        };
        self.ask(action, game, &Subject::default(), timeout)
    }

    /// Asks Vortex to leave `files` (below the data directory) out of the
    /// mods `leave_out` and to deploy them again from the mods `provide`,
    /// through its file overrides, and then, if `deploy`, to deploy. Mods
    /// are named by their folder in the staging directory. At most
    /// [`MAX_OVERRIDE_FILES`] files. An extension older than 0.11.0 would
    /// take at most 200 and always deploy, so nothing is sent to one
    /// ([`LinkError::ExtensionTooOld`]); more files than the maximum are
    /// refused as well ([`LinkError::TooManyFiles`]).
    pub fn file_overrides(
        &self,
        game: &str,
        files: &[&str],
        leave_out: &[&str],
        provide: &[&str],
        deploy: bool,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        if files.len() > MAX_OVERRIDE_FILES {
            return Err(LinkError::TooManyFiles);
        }
        match self.running_extension() {
            None => return Err(LinkError::NotRunning),
            Some(running) if !at_least(&running, FILE_OVERRIDES_SINCE) => {
                return Err(LinkError::ExtensionTooOld);
            }
            Some(_) => {}
        }
        let subject = Subject {
            files,
            leave_out,
            provide,
            // Not sent when it is the default, which every version knows.
            deploy: (!deploy).then_some(false),
            ..Subject::default()
        };
        self.ask("file-overrides", game, &subject, timeout)
    }

    /// Asks Vortex to deploy, as its own Deploy button does (ADR 0115).
    /// A reply of `deploying` means Vortex has begun; it is not waited
    /// for. Since extension 0.11.0.
    pub fn deploy(&self, game: &str, timeout: Duration) -> Result<Reply, LinkError> {
        self.ask("deploy", game, &Subject::default(), timeout)
    }

    fn ask(
        &self,
        action: &str,
        game: &str,
        subject: &Subject<'_>,
        timeout: Duration,
    ) -> Result<Reply, LinkError> {
        self.ask_observed(action, game, subject, timeout, &|| {})
    }

    /// [`Link::ask`], calling `on_sent` once the request is in the shared folder.
    fn ask_observed(
        &self,
        action: &str,
        game: &str,
        subject: &Subject<'_>,
        timeout: Duration,
        on_sent: &dyn Fn(),
    ) -> Result<Reply, LinkError> {
        if self.running_extension().is_none() {
            return Err(LinkError::NotRunning);
        }

        let timeout = timeout.min(MAX_WAIT);
        self.remove_stale_replies();
        let id = request_id();
        let file_name = format!("{id}.json");
        let request_file = self.dir.join("requests").join(&file_name);
        let reply_file = self.dir.join("results").join(&file_name);
        let request = Request {
            protocol: PROTOCOL,
            id: &id,
            action,
            game,
            mod_id: subject.mod_id,
            path: subject.path,
            plugin: subject.plugin,
            after: subject.after,
            enabled: subject.enabled,
            deploy: subject.deploy,
            tick: subject.tick.iter().map(TickRequest::of).collect(),
            untick: subject.untick.iter().map(TickRequest::of).collect(),
            files: subject.files,
            leave_out: subject.leave_out,
            provide: subject.provide,
            plugins: subject.plugins,
            except: subject.except,
            enable: subject.enable,
            created_at: now_ms(),
        };

        // Written under another name first, so that the extension never
        // reads half a request.
        let temporary = request_file.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_vec(&request)?)?;
        std::fs::rename(&temporary, &request_file)?;
        on_sent();

        let deadline = Instant::now() + timeout;
        let mut unreadable = None;
        loop {
            if let Ok(text) = std::fs::read_to_string(&reply_file) {
                // The reply is deleted only once it has been understood: a
                // half-written one is read again on the next round.
                match serde_json::from_str::<Reply>(&text) {
                    Ok(reply) => {
                        let _ = std::fs::remove_file(&reply_file);
                        return Ok(reply);
                    }
                    Err(error) => unreadable = Some(error),
                }
            }
            if Instant::now() >= deadline {
                // Withdrawn, so that a request the extension has not yet
                // taken is not carried out when nobody expects it any
                // more. One it has taken already may still be carried out;
                // its late reply is removed by a later request.
                let _ = std::fs::remove_file(&request_file);
                return Err(match unreadable {
                    Some(error) => {
                        let _ = std::fs::remove_file(&reply_file);
                        LinkError::InvalidReply(error)
                    }
                    None => LinkError::NoAnswer,
                });
            }
            std::thread::sleep(POLL_EVERY);
        }
    }
}

/// The folder of the extension, given the directory in which Vortex keeps
/// its data (`%APPDATA%\Vortex` on Windows).
pub fn extension_dir(vortex_data_dir: &Path) -> PathBuf {
    vortex_data_dir.join("plugins").join(EXTENSION_FOLDER)
}

/// The version of the extension this Mod Mallet contains.
pub fn extension_version() -> Option<String> {
    #[derive(Deserialize)]
    struct Info {
        version: String,
    }
    serde_json::from_str::<Info>(EXTENSION_INFO)
        .ok()
        .map(|info| info.version)
}

/// Whether the extension is installed in Vortex in exactly the version
/// this Mod Mallet contains.
pub fn extension_is_current(vortex_data_dir: &Path) -> bool {
    let dir = extension_dir(vortex_data_dir);
    let same = |file: &str, expected: &str| {
        std::fs::read_to_string(dir.join(file)).is_ok_and(|found| found == expected)
    };
    same("index.js", EXTENSION_INDEX) && same("info.json", EXTENSION_INFO)
}

/// How the files of the extension in Vortex's plugin folder compare with
/// the ones this Mod Mallet contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionFiles {
    /// There is no extension in Vortex's plugin folder.
    Missing,
    /// Both files are the ones this Mod Mallet contains.
    Current,
    /// The version in the folder is lower than the one this Mod Mallet
    /// contains.
    Older,
    /// The version in the folder is higher than the one this Mod Mallet
    /// contains.
    Newer,
    /// The same version (or one that cannot be compared) with other files:
    /// a changed or half-written install.
    Different,
}

/// The extension as it lies in Vortex's plugin folder, whether Vortex has
/// loaded it or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledExtension {
    /// The version its `info.json` names.
    pub version: Option<String>,
    /// How its files compare with the bundled ones.
    pub files: ExtensionFiles,
    /// When its code was last written, in milliseconds since 1970.
    pub written_at_ms: Option<u64>,
}

/// The extension running in Vortex right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningExtension {
    /// The version it names.
    pub version: String,
    /// When it started, in milliseconds since 1970, where it says.
    pub started_at_ms: Option<u64>,
}

/// What lies in the extension folder below `vortex_data_dir`: the
/// installed version (read from the installed `info.json`, not from the
/// bundled one) and how the files compare with the bundled ones.
pub fn installed_extension(vortex_data_dir: &Path) -> InstalledExtension {
    #[derive(Deserialize)]
    struct Info {
        version: String,
    }
    let dir = extension_dir(vortex_data_dir);
    let info = std::fs::read_to_string(dir.join("info.json")).ok();
    let version = info
        .as_deref()
        .and_then(|text| serde_json::from_str::<Info>(text).ok())
        .map(|info| info.version);
    let written_at_ms = std::fs::metadata(dir.join("index.js"))
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
    let files = if info.is_none() {
        ExtensionFiles::Missing
    } else if extension_is_current(vortex_data_dir) {
        ExtensionFiles::Current
    } else {
        let bundled = extension_version().as_deref().and_then(version_parts);
        match (version.as_deref().and_then(version_parts), bundled) {
            (Some(installed), Some(bundled)) if installed < bundled => ExtensionFiles::Older,
            (Some(installed), Some(bundled)) if installed > bundled => ExtensionFiles::Newer,
            _ => ExtensionFiles::Different,
        }
    };
    InstalledExtension {
        version,
        files,
        written_at_ms,
    }
}

/// How much earlier than the folder's code a start may be before the code
/// counts as older: a file's time is read to the second on some disks and a
/// start is written a moment after the extension loads.
const LEEWAY_MS: u64 = 3_000;

/// Whether Vortex runs other code than the one in its plugin folder (usually
/// older, but a newer one needs a restart just the same): another version
/// string, or, with the same string, a start before the
/// folder's code was written (an update that kept the version). Without a
/// start time of the running one the version string is all there is to go by.
pub fn runs_other_code(installed: &InstalledExtension, running: &RunningExtension) -> bool {
    if installed
        .version
        .as_deref()
        .is_some_and(|version| version != running.version)
    {
        return true;
    }
    match (running.started_at_ms, installed.written_at_ms) {
        (Some(started), Some(written)) => started.saturating_add(LEEWAY_MS) < written,
        _ => false,
    }
}

/// Puts the extension into Vortex's plugin folder, replacing an older
/// version. Vortex loads it the next time it starts.
///
/// This is the one place where Mod Mallet writes into Vortex's data
/// directory, and it only ever writes its own two files into its own
/// folder there. It must be started by the user.
pub fn install_extension(vortex_data_dir: &Path) -> std::io::Result<PathBuf> {
    let dir = extension_dir(vortex_data_dir);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("index.js"), EXTENSION_INDEX)?;
    std::fs::write(dir.join("info.json"), EXTENSION_INFO)?;
    Ok(dir)
}

/// A name for a request that no other request has: the time and the
/// process, and a counter for two requests in the same instant. Only
/// hexadecimal digits and `-`, which is all the extension accepts.
fn request_id() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let count = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{nanos:x}-{:x}-{count:x}", std::process::id())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// The first version of the extension that ticks installer options in
/// advance (`tick`).
const TICKS_SINCE: [u64; 3] = [0, 6, 0];

/// The first version of the extension that leaves installer options out
/// of a reinstall (`untick`).
const LEAVES_OUT_SINCE: [u64; 3] = [0, 10, 0];

/// The first version of the extension that takes file overrides, up to
/// [`MAX_OVERRIDE_FILES`] files at a time, and deploys only when asked
/// (ADR 0115).
const FILE_OVERRIDES_SINCE: [u64; 3] = [0, 11, 0];

/// The first version of the extension that switches an installed patch
/// on, keeps plugins last, takes rules back and sorts (ADR 0116).
pub const HOUSEKEEPING_SINCE: [u64; 3] = [0, 12, 0];

/// Whether the extension in version `running` is at least `since`. A
/// version that cannot be read counts as too old.
pub fn at_least(running: &str, since: [u64; 3]) -> bool {
    version_parts(running).is_some_and(|version| version >= since)
}

/// Whether the extension in version `running` carries out a reinstall with
/// these options as asked. An older one takes the request and ignores
/// what it does not know, so a reinstall meant to leave an option out
/// would install it again; such a request is not to be sent. A version
/// that cannot be read counts as too old.
pub fn reinstall_understood(running: &str, tick: &[OptionToTick], untick: &[OptionToTick]) -> bool {
    let needed = if !untick.is_empty() {
        LEAVES_OUT_SINCE
    } else if !tick.is_empty() {
        TICKS_SINCE
    } else {
        return true;
    };
    version_parts(running).is_some_and(|version| version >= needed)
}

/// The numbers of a version such as `0.10.0`, or `0.10.0-dev`; `None`
/// for anything else.
fn version_parts(version: &str) -> Option<[u64; 3]> {
    let plain = version.trim().split(['-', '+']).next()?;
    let mut parts = plain.split('.').map(|part| part.parse::<u64>().ok());
    let version = [
        parts.next()??,
        parts.next()??,
        parts.next().unwrap_or(Some(0))?,
    ];
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn option(name: &str) -> OptionToTick {
        OptionToTick {
            page: 1,
            pages: 1,
            step: "Patches".to_owned(),
            group: "Patches".to_owned(),
            option: name.to_owned(),
            index: 0,
            description: String::new(),
        }
    }

    #[test]
    fn housekeeping_needs_extension_0_12() {
        assert!(!at_least("0.11.0", HOUSEKEEPING_SINCE));
        assert!(at_least("0.12.0", HOUSEKEEPING_SINCE));
        assert!(at_least("0.12.0-dev", HOUSEKEEPING_SINCE));
        assert!(at_least("1.0", HOUSEKEEPING_SINCE));
        assert!(!at_least("new", HOUSEKEEPING_SINCE));
    }

    #[test]
    fn a_reinstall_that_leaves_options_out_needs_extension_0_10() {
        let open = [option("Open City")];
        // 0.9's `withTicked` took no `untick`: it would tick the option again.
        assert!(!reinstall_understood("0.9.0", &[], &open));
        assert!(reinstall_understood("0.10.0", &[], &open));
        assert!(reinstall_understood("0.10.1-dev", &open, &open));
        assert!(reinstall_understood("1.0", &[], &open));
        assert!(!reinstall_understood("0.5.2", &open, &[]));
        assert!(reinstall_understood("0.6.0", &open, &[]));
        assert!(reinstall_understood("0.1.0", &[], &[]));
        for unreadable in ["", "new", "0.x.0", "0.10.0.1"] {
            assert!(
                !reinstall_understood(unreadable, &[], &open),
                "{unreadable}"
            );
        }
    }

    proptest::proptest! {
        #[test]
        fn reading_a_version_never_panics(version in ".*") {
            let _ = reinstall_understood(&version, &[], &[option("A")]);
        }
    }

    /// A shared folder with the directories the extension creates.
    fn shared_folder() -> (tempfile::TempDir, Link) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("requests")).unwrap();
        fs::create_dir_all(dir.path().join("results")).unwrap();
        let link = Link::new(dir.path().to_path_buf());
        (dir, link)
    }

    fn write_status(dir: &Path, heartbeat_at: u64) {
        write_status_as(dir, "0.1.0", heartbeat_at);
    }

    fn write_status_as(dir: &Path, version: &str, heartbeat_at: u64) {
        fs::write(
            dir.join("status.json"),
            format!(
                r#"{{"protocol":1,"extensionVersion":"{version}","startedAt":1,"heartbeatAt":{heartbeat_at}}}"#
            ),
        )
        .unwrap();
    }

    /// Plays the extension: answers the first request that appears with
    /// `reply` and returns the request it saw.
    fn answer_next_request(dir: PathBuf, reply: &'static str) -> std::thread::JoinHandle<String> {
        std::thread::spawn(move || {
            loop {
                let request = fs::read_dir(dir.join("requests"))
                    .unwrap()
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .find(|path| path.extension().is_some_and(|ext| ext == "json"));
                if let Some(request) = request {
                    let text = fs::read_to_string(&request).unwrap();
                    fs::remove_file(&request).unwrap();
                    let name = request.file_name().unwrap();
                    fs::write(dir.join("results").join(name), reply).unwrap();
                    return text;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    }

    #[test]
    fn the_extension_counts_as_running_while_it_reports_in() {
        let (dir, link) = shared_folder();
        assert_eq!(link.running_extension(), None);

        write_status(dir.path(), now_ms());
        assert_eq!(link.running_extension().as_deref(), Some("0.1.0"));

        // A status from a minute ago is from a Vortex that has been closed.
        write_status(dir.path(), now_ms() - 60_000);
        assert_eq!(link.running_extension(), None);

        fs::write(dir.path().join("status.json"), "not json").unwrap();
        assert_eq!(link.running_extension(), None);
    }

    #[test]
    fn a_deployment_counts_while_the_extension_reports_it_freshly() {
        let (dir, link) = shared_folder();
        let write = |heartbeat_at: u64, deploying: &str| {
            fs::write(
                dir.path().join("status.json"),
                format!(
                    r#"{{"protocol":1,"extensionVersion":"0.13.0","startedAt":1,"heartbeatAt":{heartbeat_at}{deploying}}}"#
                ),
            )
            .unwrap();
        };
        assert!(!link.deploying());
        // An older extension does not say.
        write(now_ms(), "");
        assert!(!link.deploying());
        write(now_ms(), r#","deploying":false"#);
        assert!(!link.deploying());
        write(now_ms(), r#","deploying":true"#);
        assert!(link.deploying());
        // A Vortex that was closed in the middle of a deployment.
        write(now_ms() - 60_000, r#","deploying":true"#);
        assert!(!link.deploying());
    }

    #[test]
    fn a_request_is_written_and_the_reply_returned() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"started"}"#,
        );

        let tick = [OptionToTick {
            page: 2,
            pages: 3,
            step: "Patches".to_owned(),
            group: "Cities".to_owned(),
            option: "Vigil".to_owned(),
            index: 4,
            description: "Words of the author".to_owned(),
        }];
        let untick = [OptionToTick {
            page: 2,
            pages: 3,
            step: "Patches".to_owned(),
            group: "Cities".to_owned(),
            option: "Old Town".to_owned(),
            index: 1,
            description: String::new(),
        }];
        let reply = link
            .reinstall_mod(
                "skyrimse",
                "Patch Hub 1.0",
                &tick,
                &untick,
                Duration::from_secs(5),
            )
            .unwrap();
        assert_eq!(
            reply,
            Reply {
                ok: true,
                code: "started".to_owned(),
                detail: None
            }
        );

        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["protocol"], 1);
        assert_eq!(request["action"], "reinstall-mod");
        assert_eq!(request["game"], "skyrimse");
        assert_eq!(request["modId"], "Patch Hub 1.0");
        assert_eq!(
            request["tick"],
            serde_json::json!([{"step": "Patches", "group": "Cities", "option": "Vigil", "index": 4}])
        );
        assert_eq!(
            request["untick"],
            serde_json::json!([{"step": "Patches", "group": "Cities", "option": "Old Town", "index": 1}])
        );
        assert!(request["createdAt"].as_u64().unwrap() > 0);
        let id = request["id"].as_str().unwrap();
        assert!(id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));

        // Nothing is left behind.
        assert_eq!(
            fs::read_dir(dir.path().join("requests")).unwrap().count(),
            0
        );
        assert_eq!(fs::read_dir(dir.path().join("results")).unwrap().count(), 0);
    }

    #[test]
    fn an_install_says_when_its_request_lies_in_the_shared_folder() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"installing"}"#,
        );
        let archive = dir.path().join("My Patch.zip");
        let requests = dir.path().join("requests");
        let seen = std::cell::Cell::new(false);
        link.install_archive_observed("skyrimse", &archive, None, Duration::from_secs(5), &|| {
            // Called once the request is there for the extension to take.
            seen.set(requests.exists());
        })
        .unwrap();
        extension.join().unwrap();
        assert!(seen.get());
    }

    #[test]
    fn a_patch_to_switch_on_and_plugins_to_load_last_are_named_in_the_requests() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let own = ["My Patch - Mod Mallet Paths.esp"];

        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"installing"}"#,
        );
        let archive = dir.path().join("My Patch.zip");
        link.install_archive("skyrimse", &archive, Some(&own), Duration::from_secs(5))
            .unwrap();
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["action"], "install-archive");
        assert_eq!(request["enable"], true);
        assert_eq!(request["plugins"], serde_json::json!(own));

        // Without switching on, neither is sent: every version understands it.
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"installing"}"#,
        );
        link.install_archive("skyrimse", &archive, None, Duration::from_secs(5))
            .unwrap();
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert!(request.get("enable").is_none());
        assert!(request.get("plugins").is_none());

        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"applied"}"#,
        );
        link.load_last("skyrimse", &own, &["DynDOLOD.esp"], Duration::from_secs(5))
            .unwrap();
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["action"], "load-last");
        assert_eq!(request["plugins"], serde_json::json!(own));
        assert_eq!(request["except"], serde_json::json!(["DynDOLOD.esp"]));

        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"applied"}"#,
        );
        link.sort_plugins("skyrimse", Duration::from_secs(5))
            .unwrap();
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["action"], "sort-plugins");
    }

    #[test]
    fn plugins_to_switch_off_are_named_in_the_request() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"applied"}"#,
        );
        let reply = link
            .set_plugins_enabled(
                "skyrimse",
                &["Citizens.esp", "Lights - Citizens patch.esp"],
                false,
                Duration::from_secs(5),
            )
            .unwrap();
        assert_eq!(reply.code, "applied");
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["action"], "set-plugins-enabled");
        assert_eq!(
            request["plugins"],
            serde_json::json!(["Citizens.esp", "Lights - Citizens patch.esp"])
        );
        assert_eq!(request["enabled"], false);
        assert!(request.get("modId").is_none());
    }

    #[test]
    fn file_overrides_say_when_the_deployment_is_left_for_later() {
        let (dir, link) = shared_folder();
        write_status_as(dir.path(), "0.11.0", now_ms());
        for (deploy, sent) in [(false, Some(false)), (true, None)] {
            let extension = answer_next_request(
                dir.path().to_path_buf(),
                r#"{"id":"x","ok":true,"code":"applied"}"#,
            );
            link.file_overrides(
                "skyrimse",
                &["textures/a.dds"],
                &["Loose Mod"],
                &[],
                deploy,
                Duration::from_secs(5),
            )
            .unwrap();
            let request: serde_json::Value =
                serde_json::from_str(&extension.join().unwrap()).unwrap();
            assert_eq!(request["action"], "file-overrides");
            assert_eq!(request["leaveOut"], serde_json::json!(["Loose Mod"]));
            assert_eq!(
                request.get("deploy").and_then(serde_json::Value::as_bool),
                sent
            );
        }
    }

    #[test]
    fn file_overrides_are_not_sent_to_an_old_extension_or_with_too_many_files() {
        let (dir, link) = shared_folder();
        let ask = |link: &Link, count: usize| {
            let files = vec!["textures/a.dds"; count];
            link.file_overrides(
                "skyrimse",
                &files,
                &["Loose Mod"],
                &[],
                true,
                Duration::from_millis(300),
            )
        };
        assert!(matches!(ask(&link, 1), Err(LinkError::NotRunning)));
        write_status_as(dir.path(), "0.10.0", now_ms());
        assert!(matches!(ask(&link, 1), Err(LinkError::ExtensionTooOld)));
        write_status_as(dir.path(), "new", now_ms());
        assert!(matches!(ask(&link, 1), Err(LinkError::ExtensionTooOld)));
        write_status_as(dir.path(), "0.11.0", now_ms());
        assert!(matches!(
            ask(&link, MAX_OVERRIDE_FILES + 1),
            Err(LinkError::TooManyFiles)
        ));
        // Nothing was written for any of them.
        assert_eq!(
            fs::read_dir(dir.path().join("requests")).unwrap().count(),
            0
        );
    }

    #[test]
    fn a_half_written_reply_is_read_again_and_not_thrown_away() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let results = dir.path().join("results");
        let requests = dir.path().join("requests");
        let extension = std::thread::spawn(move || {
            loop {
                let request = fs::read_dir(&requests)
                    .unwrap()
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .find(|path| path.extension().is_some_and(|ext| ext == "json"));
                if let Some(request) = request {
                    let name = request.file_name().unwrap().to_owned();
                    fs::remove_file(&request).unwrap();
                    fs::write(results.join(&name), r#"{"ok":tr"#).unwrap();
                    std::thread::sleep(Duration::from_millis(400));
                    fs::write(
                        results.join(&name),
                        r#"{"id":"x","ok":true,"code":"applied"}"#,
                    )
                    .unwrap();
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        let reply = link
            .sort_plugins("skyrimse", Duration::from_secs(10))
            .unwrap();
        extension.join().unwrap();
        assert_eq!(reply.code, "applied");
    }

    #[test]
    fn a_reply_that_stays_unreadable_is_reported_and_removed() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(dir.path().to_path_buf(), "not json");
        let result = link.sort_plugins("skyrimse", Duration::from_millis(500));
        extension.join().unwrap();
        assert!(matches!(result, Err(LinkError::InvalidReply(_))));
        assert_eq!(fs::read_dir(dir.path().join("results")).unwrap().count(), 0);
    }

    #[test]
    fn only_old_replies_nobody_waits_for_are_cleared_before_a_request() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let old = dir.path().join("results").join("old.json");
        let fresh = dir.path().join("results").join("fresh.json");
        fs::write(&old, "{}").unwrap();
        fs::write(&fresh, "{}").unwrap();
        let long_ago = SystemTime::now() - STALE_REPLY - Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        let _ = link.sort_plugins("skyrimse", Duration::from_millis(200));
        assert!(!old.exists());
        assert!(fresh.exists());
    }

    #[test]
    fn a_deployment_is_asked_for_with_nothing_but_the_game() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":true,"code":"deploying"}"#,
        );
        let reply = link.deploy("skyrimse", Duration::from_secs(5)).unwrap();
        assert_eq!(reply.code, "deploying");
        let request: serde_json::Value = serde_json::from_str(&extension.join().unwrap()).unwrap();
        assert_eq!(request["action"], "deploy");
        assert_eq!(request["game"], "skyrimse");
        assert!(request.get("modId").is_none());
        assert!(request.get("files").is_none());
    }

    #[test]
    fn the_largest_request_for_overrides_matches_the_extension() {
        assert!(
            EXTENSION_INDEX.contains(&format!("const MAX_OVERRIDE_FILES = {MAX_OVERRIDE_FILES};"))
        );
    }

    #[test]
    fn a_refusal_is_passed_on() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let extension = answer_next_request(
            dir.path().to_path_buf(),
            r#"{"id":"x","ok":false,"code":"unknown-mod"}"#,
        );
        let reply = link
            .reinstall_mod("skyrimse", "Gone", &[], &[], Duration::from_secs(5))
            .unwrap();
        extension.join().unwrap();
        assert!(!reply.ok);
        assert_eq!(reply.code, "unknown-mod");
    }

    #[test]
    fn nothing_is_asked_of_a_vortex_that_is_not_running() {
        let (dir, link) = shared_folder();
        let result = link.reinstall_mod(
            "skyrimse",
            "Patch Hub 1.0",
            &[],
            &[],
            Duration::from_secs(5),
        );
        assert!(matches!(result, Err(LinkError::NotRunning)));
        assert_eq!(
            fs::read_dir(dir.path().join("requests")).unwrap().count(),
            0
        );
    }

    #[test]
    fn a_request_nobody_answers_is_withdrawn() {
        let (dir, link) = shared_folder();
        write_status(dir.path(), now_ms());
        let result = link.reinstall_mod(
            "skyrimse",
            "Patch Hub 1.0",
            &[],
            &[],
            Duration::from_millis(300),
        );
        assert!(matches!(result, Err(LinkError::NoAnswer)));
        assert_eq!(
            fs::read_dir(dir.path().join("requests")).unwrap().count(),
            0
        );
    }

    #[test]
    fn the_extension_is_installed_into_its_own_folder_only() {
        let vortex = tempfile::tempdir().unwrap();
        fs::create_dir_all(vortex.path().join("plugins").join("Another Extension")).unwrap();
        assert!(!extension_is_current(vortex.path()));

        let dir = install_extension(vortex.path()).unwrap();
        assert_eq!(dir, vortex.path().join("plugins").join("mod-mallet-link"));
        assert!(extension_is_current(vortex.path()));

        let mut files: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        files.sort();
        assert_eq!(files, ["index.js", "info.json"]);
        // Other extensions are left alone.
        assert_eq!(
            fs::read_dir(vortex.path().join("plugins")).unwrap().count(),
            2
        );

        // An extension that was changed, or is older, is not current.
        fs::write(dir.join("index.js"), "// older").unwrap();
        assert!(!extension_is_current(vortex.path()));
        install_extension(vortex.path()).unwrap();
        assert!(extension_is_current(vortex.path()));
    }

    #[test]
    fn the_installed_extension_is_read_from_its_own_files() {
        let vortex = tempfile::tempdir().unwrap();
        let found = installed_extension(vortex.path());
        assert_eq!(found.files, ExtensionFiles::Missing);
        assert_eq!(found.version, None);

        let dir = install_extension(vortex.path()).unwrap();
        let found = installed_extension(vortex.path());
        assert_eq!(found.files, ExtensionFiles::Current);
        assert_eq!(found.version, extension_version());
        assert!(found.written_at_ms.is_some());

        fs::write(dir.join("info.json"), r#"{"version":"0.0.1"}"#).unwrap();
        let found = installed_extension(vortex.path());
        assert_eq!(found.files, ExtensionFiles::Older);
        assert_eq!(found.version.as_deref(), Some("0.0.1"));

        fs::write(dir.join("info.json"), r#"{"version":"999.0.0"}"#).unwrap();
        assert_eq!(
            installed_extension(vortex.path()).files,
            ExtensionFiles::Newer
        );

        // The same version with other code is neither older nor newer.
        install_extension(vortex.path()).unwrap();
        fs::write(dir.join("index.js"), "// changed").unwrap();
        assert_eq!(
            installed_extension(vortex.path()).files,
            ExtensionFiles::Different
        );
    }

    #[test]
    fn older_code_is_noticed_by_version_and_by_time() {
        let installed = InstalledExtension {
            version: Some("0.13.1".to_owned()),
            files: ExtensionFiles::Current,
            written_at_ms: Some(1_000_000),
        };
        let running = |version: &str, started: Option<u64>| RunningExtension {
            version: version.to_owned(),
            started_at_ms: started,
        };
        assert!(runs_other_code(&installed, &running("0.13.0", None)));
        // The same version, started before the files were written.
        assert!(runs_other_code(
            &installed,
            &running("0.13.1", Some(900_000))
        ));
        // Started after (or within the leeway of) the write.
        assert!(!runs_other_code(
            &installed,
            &running("0.13.1", Some(1_100_000))
        ));
        assert!(!runs_other_code(
            &installed,
            &running("0.13.1", Some(998_000))
        ));
        // No start time, nothing to compare.
        assert!(!runs_other_code(&installed, &running("0.13.1", None)));
    }
    #[test]
    fn the_protocol_number_matches_the_extension() {
        assert!(EXTENSION_INDEX.contains(&format!("const PROTOCOL = {PROTOCOL};")));
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]

        /// Whatever the extension left in its status file and its
        /// `info.json`, reading them answers or declines; it never panics.
        #[test]
        fn status_and_info_of_any_text_are_read_or_declined(
            status in ".{0,200}",
            info in ".{0,200}",
            version in "[0-9a-z.+-]{0,20}",
        ) {
            let dir = tempfile::tempdir().unwrap();
            fs::write(dir.path().join("status.json"), &status).unwrap();
            let _ = Link::new(dir.path().to_path_buf()).running();
            let vortex = tempfile::tempdir().unwrap();
            let folder = vortex.path().join("plugins").join(EXTENSION_FOLDER);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("info.json"), &info).unwrap();
            let found = installed_extension(vortex.path());
            let running = RunningExtension { version, started_at_ms: Some(1) };
            let _ = runs_other_code(&found, &running);
        }
    }
}
