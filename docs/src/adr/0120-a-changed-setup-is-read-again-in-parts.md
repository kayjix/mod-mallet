# 0120 A changed setup is read again in parts, once it is quiet

- Status: accepted, amended 2026-12-17 (final audit: see the last point of the consequences)
- Date: 2026-12-16
- Read now: [Scan and findings](../features/scan-and-findings.md) and [The app shell](../features/app-shell.md) describe how this works today ([ADR 0108](0108-feature-books-describe-the-app.md))
- Changes: [ADR 0021](0021-state-from-the-link.md) (the scan reads the newer of the link's copy and the backup; the watcher compares their content, not their time)

## Context

While the app was open it looked every 5 seconds at a fingerprint of the
files a scan starts from (path, size and time) and scanned in full as soon
as it differed. On the reference setup (measured 2026-12-16) that went
wrong in five ways:

- one decision in Asset collisions made two full scans of 128 to 186
  seconds each: the file override changed the link's copy of Vortex's
  state, the deployment that followed changed the list of deployed files
  and the data folder;
- the link rewrites its copy of the state with a new `writtenAt` whenever
  anything in Vortex changes, also for Vortex's own update checks, and the
  scan reads the newer of that copy and Vortex's hourly backup, so the
  fingerprint could jump between the two files without anything changing;
- nothing waited for a change to end: a deployment writes for a while, and
  the fingerprint was taken when a scan started, so what changed during a
  scan caused the next;
- there was no partial scan: the report is one piece;
- the full check of every broken place (about 70 seconds) ran after each
  scan, and what the window measured of the places was forgotten with it.

## Decision

1. **Settle first.** A change is acted on only when what the watcher sees
   has stayed the same for 5 seconds and the link does not say the mod
   manager is deploying (`"deploying": true` in its status file). What
   the last report was made from is taken when the scan or re-check
   *ends*, not when it starts.
2. **Compare by content.** The watcher keeps one short text per *source*
   (`ChangeSource`): the plugin list, which mods are installed and on, what
   the manager records about them, the list of deployed files, what lies
   directly in the data folder, the files of Mod Mallet's patches, the
   staging folder, the extender's log, the masterlist. Files that Vortex
   rewrites without changing them are compared by a hash of their content
   (read again only when size or time moved); the state is parsed and
   split in two hashes, the mod set (ids, install paths, switched on or
   off) and the records (versions, tools), both without `writtenAt`. Only
   the state file a scan reads counts (the link's copy while it is the
   newer, else the backup), so the hourly backup catching up with the
   same content is not a second change.
3. **Say what to read again.** The engine decides from the sources that
   differ (`decide`): the patches' files give the *patches* part; the list
   of deployed files or the records give the *manager* part (who brings
   which file, the mods' records and everything the analyses derive from
   them); anything that changes the facts a scan reads (the mod
   set, a file in the data folder, a game update's log) is a *full* scan;
   the plugin list and the masterlist are the *plugins* part, which
   reads LOOT's rules again and rebuilds what depends on the plugins if
   the same plugins are active in the same order, and otherwise ends so
   that the shell scans in full. The shell gets `nothing`, `targeted` with
   the parts, or `full`.
4. **Own actions announce themselves.** When Mod Mallet hands the mod
   manager file overrides, or a patch of swap files, it tells the watcher
   which sources may change because of it (`Announced`). A patch installed
   as a mod changes the mod set; announced, that is a manager re-check,
   not a mod install. A patch that brings a plugin (moves, paths) is not
   announced: its plugin changes the facts. An announcement is used up by
   the next decision, withdrawn if the mod manager did not take the
   request, and runs out four minutes after it did (ten while the action
   runs).
5. **A re-check builds on the last scan's facts.** The engine keeps the
   facts and the findings of each analysis of the last scan in memory
   (`recheck::retain`). A re-check asks the mod manager again, reads the
   patches in the game, sets those facts in the retained ones and runs the
   analyses again (manager part), or only the analyses that depend on the
   hidden objects and only if those changed (patches part). It returns a
   whole report and stores it as the last one. With no scan of this run to
   build on, it fails and the shell scans in full.
6. **The window keeps what it shows.** A re-check replaces the report in
   place: no loading screen, a line "Updating…" with the step, findings
   the re-check brought are marked for eight seconds, and a note says how
   many came and went. What was measured of the places is carried over to
   the new report, and with the full check of every broken place kept in
   the cache under a fingerprint of the setup, so a restart does not do
   them again.
7. **One setting, three ways** replaces the live switch: *Automatic* (the
   window does what the engine says), *Ask me* (Mal says the setup
   changed; nothing runs), *Off* (only the Scan button). Someone who had
   switched live scanning off is asking.

The engine API is `poll_changes`, `rebase_changes`, `announce_changes`,
`recheck`, `kept_text` and `keep_text` (`crates/mallet-engine/src/recheck.rs`);
the types the shell sees are `WatchPoll`, `RecheckPlan`, `RecheckPart` and
`ChangeSource` (`crates/mallet-core/src/recheck.rs`, schema
`watch-poll.schema.json`). Every decision and every re-check writes a log
line that says what triggered it and what was read again.

## Consequences

- Picking a winner in Asset collisions no longer scans: the override
  changes the list of deployed files, which is a manager re-check; the
  state's `writtenAt` changes nothing. An idle Vortex causes nothing.
- A re-check is not a scan. The facts of the plugins, archives, meshes and
  models are those of the last scan: what a changed file *content* of a
  file that kept its name changes (a mesh a duel decided), and the paths
  near newly hidden objects, are read at the next full scan or at the Scan
  button. The report says so in the book, not on the screen.
- The engine holds the facts of the last scan in memory for as long as the
  program runs, in addition to what the 3D views keep.
- A load order that names other plugins or another order is still a full scan: the facts (who wins each
  record, which archives load) are decided by it when they are read. Making
  that part targeted means splitting `read_setup_in` into stages; that is
  future work.
- Extension 0.13.0 writes `deploying` into its status while Vortex
  deploys; with an older one only the 5 seconds of quiet hold a re-check
  back. Extension 0.13.1 also ends the flag when a deployment Mod Mallet
  asked for fails.
- *Amended 2026-12-17*, after the final audit; where points 1, 3, 4 and 5
  above say otherwise, this is how it works: what the last report was made
  from is the look taken when the scan or re-check *began* (a change made
  while it ran is noticed afterwards), and it is not taken after a failed
  check; the extender's log is compared by content and read again with the
  manager part, not scanned for; an announcement is not used up by the
  first decision but lasts until it runs out, because Vortex writes an
  override at once and deploys minutes later; a manager re-check first
  lists the loose files and archives the game sees and, if they are not
  those of the kept facts, ends so that the shell scans in full.

## Alternatives considered

- **A file watcher** (notifications of the system). It would still need the
  same content comparison and settling, and Vortex's writes through
  hardlinks and the network drives some setups use are not reliably
  reported. A look every 5 seconds is cheap and has no such gaps.
- **Splitting the scan into independently cached stages** now. It is the
  right end state and would make a load order change targeted, but it is a
  rewrite of `read_setup_in`; keeping the facts in memory gets the common
  case (a decision in the app, a deployment) without it.
- **Ignoring Vortex's state altogether.** The set of mods and their
  versions are what a report is about; their content has to be compared.
