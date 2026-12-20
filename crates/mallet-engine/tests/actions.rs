//! Tests of handing an action to the mod manager, with a thread that plays
//! the Vortex extension.

// Helper functions of an integration test are not inside a `#[test]`
// function, so the test exemptions in clippy.toml do not reach them.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mallet_core::{Action, ActionStatus, ModRef};
use mallet_engine::{
    EngineError, ManagerLink, ManagerOptions, install_manager_link, manager_link, run_action,
    run_actions,
};

/// A made-up Vortex: its data directory and the folder shared with its
/// extension.
struct Vortex {
    root: tempfile::TempDir,
}

impl Vortex {
    fn new() -> Self {
        let vortex = Self {
            root: tempfile::tempdir().unwrap(),
        };
        fs::create_dir_all(vortex.data_dir().join("plugins")).unwrap();
        vortex
    }

    fn data_dir(&self) -> PathBuf {
        self.root.path().join("Vortex")
    }

    fn link_dir(&self) -> PathBuf {
        self.root.path().join("bridge")
    }

    fn options(&self) -> ManagerOptions {
        ManagerOptions {
            game: None,
            vortex_data_dir: Some(self.data_dir()),
            link_dir: Some(self.link_dir()),
            timeout: Some(Duration::from_secs(5)),
            setup: None,
            by_hand: false,
        }
    }

    /// Does what the extension does when Vortex starts.
    fn start_extension(&self) {
        let version = mallet_source_vortex::link::extension_version().unwrap();
        self.start_extension_of_version(&version);
    }

    fn start_extension_of_version(&self, version: &str) {
        fs::create_dir_all(self.link_dir().join("requests")).unwrap();
        fs::create_dir_all(self.link_dir().join("results")).unwrap();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();
        fs::write(
            self.link_dir().join("status.json"),
            format!(r#"{{"protocol":1,"extensionVersion":"{version}","heartbeatAt":{now}}}"#),
        )
        .unwrap();
    }

    /// Answers the next request with `reply`, as the extension would, and
    /// returns the mod that was asked for.
    fn answer_next_request(&self, reply: &'static str) -> std::thread::JoinHandle<String> {
        let dir = self.link_dir();
        std::thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            loop {
                assert!(
                    std::time::Instant::now() < deadline,
                    "no request reached the link folder within 10 seconds"
                );
                if let Some(request) = first_json(&dir.join("requests")) {
                    let text = fs::read_to_string(&request).unwrap();
                    fs::remove_file(&request).unwrap();
                    fs::write(
                        dir.join("results").join(request.file_name().unwrap()),
                        reply,
                    )
                    .unwrap();
                    let request: serde_json::Value = serde_json::from_str(&text).unwrap();
                    // What was asked for: a mod, or the archive to install,
                    // else the action.
                    let asked = request["modId"]
                        .as_str()
                        .or(request["path"].as_str())
                        .or(request["action"].as_str());
                    return asked.unwrap().to_owned();
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        })
    }
}

fn first_json(dir: &Path) -> Option<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
}

fn reinstall(source: &str) -> Action {
    Action::ReinstallMod {
        mod_ref: ModRef {
            source: source.to_owned(),
            id: "Patch Hub 1.0".to_owned(),
            name: "Patch Hub".to_owned(),
        },
        tick: Vec::new(),
        untick: Vec::new(),
    }
}

#[test]
fn without_the_link_nothing_is_asked_of_vortex() {
    let vortex = Vortex::new();
    assert_eq!(
        manager_link(&vortex.options()),
        ManagerLink {
            installed: false,
            running: false,
            restart_needed: false,
        }
    );
    let outcome = run_action(&reinstall("vortex"), &vortex.options());
    assert_eq!(outcome.status, ActionStatus::LinkMissing);
}

#[test]
fn installing_the_link_puts_it_into_vortex_plugin_folder() {
    let vortex = Vortex::new();
    let installed_to = install_manager_link(&vortex.options()).unwrap();
    assert_eq!(
        installed_to,
        vortex.data_dir().join("plugins").join("mod-mallet-link")
    );
    assert!(installed_to.join("index.js").is_file());
    assert!(installed_to.join("info.json").is_file());

    // Installed, but Vortex has not been restarted to load it.
    assert_eq!(
        manager_link(&vortex.options()),
        ManagerLink {
            installed: true,
            running: false,
            restart_needed: false,
        }
    );
    let outcome = run_action(&reinstall("vortex"), &vortex.options());
    assert_eq!(outcome.status, ActionStatus::ManagerNotRunning);
}

#[test]
fn the_link_is_not_installed_where_there_is_no_vortex() {
    let vortex = Vortex::new();
    let options = ManagerOptions {
        vortex_data_dir: Some(vortex.root.path().join("No Vortex Here")),
        ..vortex.options()
    };
    assert!(matches!(
        install_manager_link(&options),
        Err(EngineError::ManagerNotFound)
    ));
    assert!(!vortex.root.path().join("No Vortex Here").exists());
}

#[test]
fn a_reinstall_is_handed_to_the_running_vortex() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    assert!(manager_link(&vortex.options()).running);

    let extension = vortex.answer_next_request(r#"{"ok":true,"code":"started"}"#);
    let outcome = run_action(&reinstall("vortex"), &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Started);
    assert_eq!(extension.join().unwrap(), "Patch Hub 1.0");
}

#[test]
fn a_vortex_that_still_runs_an_older_link_has_to_be_restarted() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension_of_version("0.0.1");
    assert_eq!(
        manager_link(&vortex.options()),
        ManagerLink {
            installed: true,
            running: true,
            restart_needed: true,
        }
    );

    vortex.start_extension();
    assert!(!manager_link(&vortex.options()).restart_needed);
}

#[test]
fn a_reinstall_that_leaves_options_out_is_not_sent_to_an_older_link() {
    // The user has just installed the new link, but Vortex still runs
    // 0.9.0, which would ignore `untick` and tick the option again.
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension_of_version("0.9.0");
    let leave_out = Action::ReinstallMod {
        mod_ref: ModRef {
            source: "vortex".to_owned(),
            id: "Patch Hub 1.0".to_owned(),
            name: "Patch Hub".to_owned(),
        },
        tick: Vec::new(),
        untick: vec![mallet_core::OptionToTick {
            page: 1,
            pages: 1,
            step: "Patches".to_owned(),
            group: "Cities".to_owned(),
            option: "Open City".to_owned(),
            index: 0,
            description: String::new(),
        }],
    };
    let outcome = run_action(&leave_out, &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Unsupported);
    assert_eq!(outcome.detail.as_deref(), Some("0.9.0"));
    assert_eq!(first_json(&vortex.link_dir().join("requests")), None);

    // A reinstall without options is still understood.
    let extension = vortex.answer_next_request(r#"{"ok":true,"code":"started"}"#);
    let outcome = run_action(&reinstall("vortex"), &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Started);
    extension.join().unwrap();

    // Once Vortex runs the new one, it goes through.
    vortex.start_extension();
    let extension = vortex.answer_next_request(r#"{"ok":true,"code":"started"}"#);
    let outcome = run_action(&leave_out, &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Started);
    assert_eq!(extension.join().unwrap(), "Patch Hub 1.0");
}

#[test]
fn hiding_objects_writes_a_patch_and_hands_it_to_vortex() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();

    let extension = vortex.answer_next_request(r#"{"ok":true,"code":"installing"}"#);
    let patch = mallet_core::Patch {
        name: mallet_core::DEFAULT_PATCH_NAME.to_owned(),
        author: None,
        version: None,
        parts: vec![mallet_core::PatchPart {
            plugin: "Village.esp".to_owned(),
            against: Some("Town.esp".to_owned()),
            objects: vec![mallet_core::ObjectRef {
                plugin: "Village.esp".to_owned(),
                local_id: 0x812,
            }],
        }],
        ..mallet_core::Patch::default()
    };
    let outcome = run_action(
        &Action::HideObjects {
            patch: Box::new(patch),
        },
        &vortex.options(),
    );

    assert_eq!(outcome.status, ActionStatus::Installing);
    let archive = PathBuf::from(extension.join().unwrap());
    // The patch lies next to the shared folder, where the extension looks.
    assert_eq!(
        archive.parent(),
        Some(vortex.root.path().join("patches").as_path())
    );
    let bytes = fs::read(&archive).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(
        archive.file_name().and_then(|name| name.to_str()),
        Some("Mod Mallet Patch.zip")
    );
    assert!(text.contains("Mod Mallet Patch - Village - Town_SWAP.ini"));
    assert!(text.contains("fomod/ModuleConfig.xml"));
    assert!(text.contains("0x812~Village.esp|0x3B~Skyrim.esm"));
}

#[test]
fn nothing_to_hide_asks_nothing_of_vortex() {
    let vortex = Vortex::new();
    let outcome = run_action(
        &Action::HideObjects {
            patch: Box::new(mallet_core::Patch {
                name: mallet_core::DEFAULT_PATCH_NAME.to_owned(),
                ..mallet_core::Patch::default()
            }),
        },
        &vortex.options(),
    );
    assert_eq!(outcome.status, ActionStatus::Failed);
    assert!(!vortex.root.path().join("patches").exists());
}

#[test]
fn what_vortex_refuses_is_passed_on() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();

    for (reply, expected) in [
        (
            r#"{"ok":false,"code":"unknown-mod"}"#,
            ActionStatus::UnknownMod,
        ),
        (
            r#"{"ok":false,"code":"archive-missing"}"#,
            ActionStatus::ArchiveMissing,
        ),
        (
            r#"{"ok":false,"code":"wrong-game"}"#,
            ActionStatus::WrongGame,
        ),
        (
            r#"{"ok":false,"code":"unsupported"}"#,
            ActionStatus::Unsupported,
        ),
        (
            r#"{"ok":false,"code":"failed","detail":"disk full"}"#,
            ActionStatus::Failed,
        ),
        (
            r#"{"ok":false,"code":"something new"}"#,
            ActionStatus::Failed,
        ),
    ] {
        let extension = vortex.answer_next_request(reply);
        let outcome = run_action(&reinstall("vortex"), &vortex.options());
        extension.join().unwrap();
        assert_eq!(outcome.status, expected, "{reply}");
    }
}

#[test]
fn a_vortex_that_does_not_answer_is_reported_as_such() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let options = ManagerOptions {
        timeout: Some(Duration::from_millis(300)),
        ..vortex.options()
    };
    let outcome = run_action(&reinstall("vortex"), &options);
    assert_eq!(outcome.status, ActionStatus::NoAnswer);
    // The request was withdrawn.
    assert_eq!(first_json(&vortex.link_dir().join("requests")), None);
}

#[test]
fn a_mod_of_another_manager_cannot_be_reinstalled_through_vortex() {
    let vortex = Vortex::new();
    let outcome = run_action(&reinstall("mo2"), &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Unsupported);
}

/// A made-up game whose master places one object outside, at 100, 200.
fn game_with_one_object(root: &Path) -> mallet_engine::ScanOptions {
    use mallet_formats_bethesda::fixture::{self, RecordSpec};
    let game_dir = root.join("Game");
    let local_dir = root.join("Local");
    fs::create_dir_all(game_dir.join("Data")).unwrap();
    fs::create_dir_all(&local_dir).unwrap();
    let mut grid = 0i32.to_le_bytes().to_vec();
    grid.extend(0i32.to_le_bytes());
    grid.extend(0u32.to_le_bytes());
    let world = RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"));
    let cell = RecordSpec::new(*b"CELL", 0x9001).with(*b"XCLC", grid);
    let object = fixture::reference(0x812, 0x10, [100.0, 200.0, 0.0], [0.0; 3], None);
    fs::write(
        game_dir.join("Data").join("Skyrim.esm"),
        fixture::plugin_with_raw_groups(
            &[],
            1,
            &[fixture::worldspace(&world, &[(cell, vec![object])])],
        ),
    )
    .unwrap();
    fs::write(local_dir.join("plugins.txt"), "").unwrap();
    mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        local_dir: Some(local_dir),
        ..mallet_engine::ScanOptions::default()
    }
}

fn lifted(local_id: u32) -> mallet_core::moves::Moves {
    mallet_core::moves::Moves {
        moves: vec![mallet_core::moves::ObjectMove {
            object: mallet_core::ObjectRef {
                plugin: "Skyrim.esm".to_owned(),
                local_id,
            },
            cell: None,
            from: [100, 200, 0],
            offset: [0, 0, 10],
            turn: 0,
            teleport: None,
            restore: None,
        }],
    }
}

#[test]
fn a_patch_that_only_moves_writes_its_plugin_and_hands_it_to_vortex() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let options = ManagerOptions {
        setup: Some(game_with_one_object(vortex.root.path())),
        ..vortex.options()
    };

    let extension = vortex.answer_next_request(r#"{"ok":true,"code":"installing"}"#);
    let patch = mallet_core::Patch {
        name: "Lift".to_owned(),
        moves: Some(lifted(0x812)),
        ..mallet_core::Patch::default()
    };
    let outcome = run_action(
        &Action::HideObjects {
            patch: Box::new(patch),
        },
        &options,
    );

    assert_eq!(outcome.status, ActionStatus::Installing);
    let archive = PathBuf::from(extension.join().unwrap());
    assert_eq!(
        archive.parent(),
        Some(vortex.root.path().join("patches").as_path())
    );
    assert_eq!(
        archive.file_name().and_then(|name| name.to_str()),
        Some("Lift.zip")
    );
    let bytes = fs::read(&archive).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Lift - Mod Mallet Moves.esp"));
    assert!(text.contains("TES4"));
    // Nothing was written into the game.
    let data: Vec<_> = fs::read_dir(vortex.root.path().join("Game").join("Data"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .collect();
    assert_eq!(data, ["Skyrim.esm"]);
}

/// Answers the next `replies.len()` requests in turn, as the extension
/// would, and returns them.
fn answer_requests(
    vortex: &Vortex,
    replies: &'static [&'static str],
) -> std::thread::JoinHandle<Vec<serde_json::Value>> {
    let dir = vortex.link_dir();
    std::thread::spawn(move || {
        let mut asked = Vec::new();
        for reply in replies {
            loop {
                if let Some(request) = first_json(&dir.join("requests")) {
                    let text = fs::read_to_string(&request).unwrap();
                    fs::remove_file(&request).unwrap();
                    fs::write(
                        dir.join("results").join(request.file_name().unwrap()),
                        reply,
                    )
                    .unwrap();
                    asked.push(serde_json::from_str(&text).unwrap());
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        asked
    })
}

fn leave_out(id: &str, files: &[&str]) -> Action {
    Action::FileOverrides {
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        leave_out: vec![ModRef {
            source: "vortex".to_owned(),
            id: id.to_owned(),
            name: id.to_owned(),
        }],
        provide: Vec::new(),
    }
}

#[test]
fn decided_duels_are_deployed_once_after_the_last() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let extension = answer_requests(
        &vortex,
        &[
            r#"{"id":"x","ok":true,"code":"applied"}"#,
            r#"{"id":"x","ok":true,"code":"applied"}"#,
            r#"{"id":"x","ok":true,"code":"deploying"}"#,
        ],
    );
    let outcomes = run_actions(
        &[
            leave_out("Flora", &["textures/a.dds"]),
            leave_out("Trees", &["meshes/b.nif"]),
        ],
        true,
        &vortex.options(),
    );
    let asked = extension.join().unwrap();
    assert_eq!(
        outcomes
            .iter()
            .map(|outcome| outcome.status)
            .collect::<Vec<_>>(),
        [
            ActionStatus::Applied,
            ActionStatus::Applied,
            ActionStatus::Deploying
        ]
    );
    assert_eq!(asked[0]["action"], "file-overrides");
    assert_eq!(asked[0]["deploy"], false);
    assert_eq!(asked[1]["deploy"], false);
    assert_eq!(asked[2]["action"], "deploy");
}

#[test]
fn a_batch_that_is_to_deploy_later_asks_for_no_deployment() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let extension = answer_requests(&vortex, &[r#"{"id":"x","ok":true,"code":"applied"}"#]);
    let outcomes = run_actions(
        &[leave_out("Flora", &["textures/a.dds"])],
        false,
        &vortex.options(),
    );
    extension.join().unwrap();
    assert_eq!(outcomes.len(), 1);
}

#[test]
fn many_files_are_asked_for_in_several_requests_and_deployed_after_the_last() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let extension = answer_requests(
        &vortex,
        &[
            r#"{"id":"x","ok":true,"code":"applied"}"#,
            r#"{"id":"x","ok":true,"code":"applied"}"#,
        ],
    );
    let files: Vec<String> = (0..2500).map(|at| format!("textures/{at}.dds")).collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let outcome = run_action(&leave_out("Flora", &files), &vortex.options());
    let asked = extension.join().unwrap();
    assert_eq!(outcome.status, ActionStatus::Applied);
    assert_eq!(asked[0]["files"].as_array().unwrap().len(), 2000);
    assert_eq!(asked[0]["deploy"], false);
    assert_eq!(asked[1]["files"].as_array().unwrap().len(), 500);
    // The last one deploys, as every version of the extension does.
    assert!(asked[1].get("deploy").is_none());
}

#[test]
fn an_older_link_still_running_is_not_asked_to_deploy() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension_of_version("0.10.0");
    for action in [Action::Deploy, leave_out("Flora", &["textures/a.dds"])] {
        let outcome = run_action(&action, &vortex.options());
        assert_eq!(outcome.status, ActionStatus::Unsupported, "{action:?}");
    }
    // Nothing was written for the old link to misread.
    assert!(first_json(&vortex.link_dir().join("requests")).is_none());
}

#[test]
fn an_older_link_is_not_asked_to_keep_plugins_last_or_sort() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension_of_version("0.11.0");
    let own = vec!["My Patch - Mod Mallet Paths.esp".to_owned()];
    for action in [
        Action::SortPlugins,
        Action::LoadLast {
            plugins: own.clone(),
            except: Vec::new(),
        },
        Action::StopLoadLast { plugins: own },
        Action::RemoveLoadAfter {
            plugin: "Faces.esp".to_owned(),
            after: "College.esp".to_owned(),
        },
    ] {
        let outcome = run_action(&action, &vortex.options());
        assert_eq!(outcome.status, ActionStatus::Unsupported, "{action:?}");
    }
    assert!(first_json(&vortex.link_dir().join("requests")).is_none());
}

#[test]
fn a_current_link_is_asked_to_keep_plugins_last_and_to_sort() {
    let vortex = Vortex::new();
    install_manager_link(&vortex.options()).unwrap();
    vortex.start_extension();
    let extension = vortex.answer_next_request(r#"{"id":"x","ok":true,"code":"applied"}"#);
    let outcome = run_action(
        &Action::LoadLast {
            plugins: vec!["My Patch - Mod Mallet Paths.esp".to_owned()],
            except: vec!["DynDOLOD.esp".to_owned()],
        },
        &vortex.options(),
    );
    assert_eq!(outcome.status, ActionStatus::Applied);
    assert_eq!(extension.join().unwrap(), "load-last");

    let extension = vortex.answer_next_request(r#"{"id":"x","ok":true,"code":"applied"}"#);
    let outcome = run_action(&Action::SortPlugins, &vortex.options());
    assert_eq!(outcome.status, ActionStatus::Applied);
    assert_eq!(extension.join().unwrap(), "sort-plugins");
}

/// A patch that hides one object and has these decisions in its manifest.
fn patch_with_decisions(name: &str, decisions: &[(&str, &str)]) -> mallet_core::Patch {
    mallet_core::Patch {
        name: name.to_owned(),
        parts: vec![mallet_core::PatchPart {
            plugin: "Village.esp".to_owned(),
            against: None,
            objects: vec![mallet_core::ObjectRef {
                plugin: "Village.esp".to_owned(),
                local_id: 0x812,
            }],
        }],
        manifest: Some(mallet_core::PatchManifest {
            format: mallet_core::PATCH_MANIFEST_FORMAT,
            name: name.to_owned(),
            decisions: decisions
                .iter()
                .map(|(key, value)| ((*key).to_owned(), Some((*value).to_owned())))
                .collect(),
            ..mallet_core::PatchManifest::default()
        }),
        ..mallet_core::Patch::default()
    }
}

#[test]
fn a_patch_says_where_it_decides_what_a_patch_written_before_decides_otherwise() {
    use mallet_core::patch_clash::ClashKind;

    let vortex = Vortex::new();
    let options = vortex.options();
    let first = mallet_engine::create_patch(
        &patch_with_decisions("Hides", &[("object:Village.esp|812", "Village.esp")]),
        &options,
    )
    .unwrap();
    assert_eq!(first.clashes, Vec::new());

    let second = mallet_engine::create_patch(
        &patch_with_decisions("Moves", &[("move:village.esp|812", "{}")]),
        &options,
    )
    .unwrap();
    assert_eq!(second.clashes.len(), 1);
    assert_eq!(second.clashes[0].patch, "Hides");
    assert_eq!(second.clashes[0].kind, ClashKind::HiddenAndMoved);

    // Writing the first again does not clash with its own older version,
    // only with the other one.
    let again = mallet_engine::create_patch(
        &patch_with_decisions("Hides", &[("object:Village.esp|812", "Village.esp")]),
        &options,
    )
    .unwrap();
    assert_eq!(again.clashes.len(), 1);
    assert_eq!(again.clashes[0].patch, "Moves");
}
