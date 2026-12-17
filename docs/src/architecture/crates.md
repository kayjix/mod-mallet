# Crates and their rules

The workspace is split into crates so that the compiler enforces the
architecture. A crate can only use what it depends on, and the allowed
dependencies are few.

```mermaid
flowchart TD
    cli[mallet-cli] --> engine
    desktop[mallet-desktop] --> engine
    cli --> messages
    desktop --> messages
    xtask --> cli
    xtask --> messages

    engine[mallet-engine] --> analysis
    engine --> game
    engine --> vortex
    engine --> mo2
    engine --> store
    engine --> fomod
    engine --> unpack
    engine --> knowledge

    analysis[mallet-analysis] --> core
    game[mallet-game-bethesda] --> core
    game --> formats[mallet-formats-bethesda]
    fomod[mallet-format-fomod] --> core
    unpack[mallet-unpack]
    vortex[mallet-source-vortex] --> core
    mo2[mallet-source-mo2] --> core
    knowledge[mallet-knowledge] --> core
    store[mallet-store] --> core
    messages[mallet-messages] --> core

    core[mallet-core]
```

| Crate | Responsibility | May depend on (inside the workspace) |
|---|---|---|
| `mallet-core` | Domain model: facts, findings, kinds, actions, the report, the plain data the parts hand each other (places, paths, patches, moves, preferences, the change a watcher reports in `recheck`), and the traits `ModSource` and `TextCache`. No I/O. | nothing |
| `mallet-analysis` | Pure functions from facts to findings and to the other results the pages show: collisions and passages, paths between mods and their repair, the generator of navigation meshes (`navmesh_gen`), the trouble report of each mod (`assessment`), duels, version changes. | `mallet-core` |
| `mallet-messages` | Texts in every language; renders findings. | `mallet-core` |
| `mallet-store` | SQLite cache: the last report, and texts that are slow to obtain. | `mallet-core` |
| `mallet-formats-bethesda` | Reads the structure of plugins, archives, meshes and textures, the formats shared by Bethesda's games, and writes the few it must: plugin records (`plugin_write`), navigation meshes (`navmesh_write`) and the navigation info map (`navi`). Reads a mesh's Havok collision (`nif_collision`). No knowledge of what a record means. | nothing |
| `mallet-game-bethesda` | Finds the games of the Bethesda family on the machine (Skyrim SE, Skyrim VR, Skyrim, Fallout 4, Fallout 4 VR, New Vegas, Fallout 3, Oblivion, Oblivion Remastered), reads their installations, and knows what their records mean (ADR 0036). Also builds the plugins Mod Mallet writes (moves, paths, doors, `NAVI`) from the plain data of `mallet-core`. | `mallet-core`, `mallet-formats-bethesda` |
| `mallet-format-fomod` | Reads FOMOD installer descriptions into the installer model of `mallet-core`. | `mallet-core` |
| `mallet-unpack` | Reads single files out of mod archives by running a 7-Zip that is on the machine. | nothing |
| `mallet-source-vortex` | Reads Vortex's deployment manifest and saved state; implements `ModSource`; asks a running Vortex to act, through the extension in `integrations/vortex-extension` (its own version, now 0.13.x). | `mallet-core` |
| `mallet-source-mo2` | Reads a Mod Organizer 2 instance: its settings, the profile in use, each mod's `meta.ini` and the names of the files in the mods' folders; implements `ModSource` and says which folders the game sees over its data directory. Writes nothing; actions become instructions (ADR 0064). | `mallet-core` |
| `mallet-knowledge` | Reads community-maintained rules about plugins, the LOOT masterlist, and evaluates their conditions with LOOT's own library (ADR 0030). | `mallet-core` |
| `mallet-engine` | Runs a scan, runs the partial re-check and the watcher that tells when one is due (`recheck`, ADR 0120), builds and proves patches and paths, hands actions to the mod manager and keeps the user's settings. The only crate that connects adapters, analyses and the store. | all of the above except `mallet-messages` |
| `mallet-cli` | The `mallet` command. | `mallet-engine`, `mallet-messages`, `mallet-core` |
| `mallet-desktop` | The Tauri app (`apps/desktop/src-tauri`). | `mallet-engine`, `mallet-messages`, `mallet-core` |
| `xtask` | Project automation: `ci`, `gen`, `docs`, `app`, the one-version check and `reference-places`. | anything |

## Where the larger parts live

A few parts span several crates, one piece in each. Where to look:

| Part | Formats | Game adapter | Analysis | Engine |
|---|---|---|---|---|
| Collisions between objects, checked with the models | `nif_geometry`, `nif_collision` (the game's own Havok collision) | `objects`, `models` | `objects`, `contact`, `separation` | `placed`, `separation`, `moves` |
| Paths between mods, their repair and the by-hand edits | `navmesh`, `navmesh_write` | `navmeshes`, `walkways`, `paths_plugin` | `paths_*`, `navmesh_repair`, `path_edits`, `reachability` | `paths`, `paths_between`, `path_edits`, `carry`, `area_paths` (the paths mode of the 3D views) |
| New paths for a place (ADR 0118, 0119) | `navi` | `navi_plugin`, `navmesh_created` | `navmesh_gen` (voxels, floors, outlines, triangles), `navmesh_quality` | `path_build`, `paths_proof` (reads the written plugin back and compares) |
| Reading a changed setup again in parts (ADR 0120) | – | – | – | `recheck` (watcher and re-check); its plain data in `mallet-core` |
| Trouble report of a mod | – | – | `assessment` | the scan in `lib.rs` |

## The rules

1. **`mallet-core` depends on no other workspace crate** and performs no file,
   process or network access.
2. **Analyses, messages, the store and adapters depend on `mallet-core`
   only.** An analysis can therefore never reach into a game or a mod
   manager, and an adapter can never depend on another adapter.
3. **Only `mallet-engine` wires things together.**
4. **The command line and the desktop app decide nothing.** If a shell needs
   logic, the logic belongs in the engine so the other shell gets it too.

Rules 1 and 2 are checked by `cargo xtask ci`, which reads the dependency
graph and fails if a crate depends on something it may not. A new crate has
to be added to the table in `xtask/src/architecture.rs` to pass.

## Crates that do not exist yet

Crates are created when the first code for them is written, not before. An
empty crate proves nothing and goes stale. None is expected next; ADR 0064
notes what further mod managers would take.
