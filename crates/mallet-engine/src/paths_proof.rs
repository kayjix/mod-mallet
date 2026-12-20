//! A written plugin of paths read back and proved: the repairs between mods
//! it carries are read as the game will read them, with every other
//! plugin, and the places a loser's version leads to are compared before
//! and after. A repair whose meshes do not read back as planned is not
//! installed.

use std::collections::BTreeMap;

use mallet_analysis::paths_between::{self, Plugins};
use mallet_analysis::paths_lost::{self, Proof};
use mallet_core::PatchPhase;
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{NavmeshShape, PlacedDestination};
use mallet_core::facts::objects::Place;
use mallet_core::paths_between::{PathFixChoice, PathLocation, PathProof};
use mallet_core::repair_proof::RepairProof;
use mallet_core::walkway_repair::is_paths_plugin;
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;

/// A folder in the system's temporary folder no other read-back uses, not
/// even one running at the same time in this process.
fn unique_folder(prefix: &str) -> std::path::PathBuf {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let number = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("{prefix}-{}-{number}", std::process::id()))
}

/// Game units per cell side.
const CELL: i32 = 4096;

/// Reads the plugin of paths `bytes`, named `own`, back with the setup
/// `scan` describes, and proves each repair between mods of `planned` (the
/// choice and its meshes as planned) on the paths as written. Repairs
/// asked for in `asked` that the plugin does not carry are listed as not
/// written. If the plugin cannot be read back, every repair it carries is
/// told as not read back as planned ([`unread`]), never as checked;
/// nothing is written anywhere but into a folder of its own in the system's
/// temporary folder, removed again.
pub(crate) fn read_back(
    scan: &ScanOptions,
    own: &str,
    bytes: &[u8],
    planned: &[(PathFixChoice, Vec<NavmeshShape>)],
    asked: &[PathFixChoice],
) -> Vec<PathProof> {
    let started = std::time::Instant::now();
    let not_written = asked
        .iter()
        .filter(|choice| !planned.iter().any(|(known, _)| known == *choice))
        .map(blank);
    if planned.is_empty() {
        // Nothing of the plugin to read back: only what it does not carry.
        return not_written.collect();
    }
    crate::patch_progress::report(PatchPhase::ReadBack, 0, planned.len());
    let Some(read) = read_with(scan, own, bytes, planned) else {
        tracing::warn!(
            plugin = own,
            repairs = planned.len(),
            "plugin of paths not read back: its repairs between mods are not proven"
        );
        let mut proofs: Vec<PathProof> = planned.iter().map(|(choice, _)| unread(choice)).collect();
        proofs.extend(not_written);
        return proofs;
    };
    let mut proofs: Vec<PathProof> = planned
        .iter()
        .enumerate()
        .map(|(at, (choice, shapes))| {
            crate::patch_progress::report(PatchPhase::ReadBack, at, planned.len());
            proof_of(&read, own, choice, shapes)
        })
        .collect();
    proofs.extend(not_written);
    tracing::info!(
        plugin = own,
        repairs = planned.len(),
        proven = proofs.iter().filter(|proof| proof.proven()).count(),
        not_as_planned = proofs
            .iter()
            .filter(|proof| proof.written && !proof.as_planned)
            .count(),
        elapsed_ms = started.elapsed().as_millis(),
        "plugin of paths read back"
    );
    proofs
}

/// The proofs when reading the plugin back failed altogether: every repair
/// it carries as not read back, those asked for and not planned as not
/// written.
pub(crate) fn unread_all(
    planned: &[(PathFixChoice, Vec<NavmeshShape>)],
    asked: &[PathFixChoice],
) -> Vec<PathProof> {
    let mut proofs: Vec<PathProof> = planned.iter().map(|(choice, _)| unread(choice)).collect();
    proofs.extend(
        asked
            .iter()
            .filter(|choice| !planned.iter().any(|(known, _)| known == *choice))
            .map(blank),
    );
    proofs
}

/// What is told of a repair the plugin carries when the plugin could not
/// be read back: it did not read back as planned, and nothing was compared.
/// The caller leaves such a repair out, as one that reads back otherwise.
fn unread(choice: &PathFixChoice) -> PathProof {
    PathProof {
        written: true,
        ..blank(choice)
    }
}

/// The proof of a repair of which nothing is known yet: not written, not
/// as planned, its places not compared.
fn blank(choice: &PathFixChoice) -> PathProof {
    PathProof {
        navmesh: choice.navmesh.clone(),
        location: choice.location.clone(),
        loser: choice.loser.clone(),
        written: false,
        as_planned: false,
        restored: Vec::new(),
        still_lost: Vec::new(),
        newly_lost: 0,
        reach_checked: false,
    }
}

/// The paths read with the written plugin.
struct Read {
    /// Every version of every mesh in the cells around the repairs, the
    /// plugin of paths last.
    navmeshes: Vec<NavmeshShape>,
    /// The places characters walk to there.
    destinations: Vec<PlacedDestination>,
    /// Which plugin builds on which.
    ancestry: mallet_game_bethesda::area::Ancestry,
    /// The game, which knows its own plugins.
    game: mallet_game_bethesda::Game,
}

/// Reads the cells of the repairs of `planned` and those around them,
/// with every plugin but Mod Mallet's own and the plugin of paths `bytes`
/// as `own` after them.
fn read_with(
    scan: &ScanOptions,
    own: &str,
    bytes: &[u8],
    planned: &[(PathFixChoice, Vec<NavmeshShape>)],
) -> Option<Read> {
    let game = scan.game().ok()?;
    let reader = reader(scan)?;
    let (mut plugins, ancestry, around) = {
        let mut reader = reader.lock().ok()?;
        let mut around = Around::default();
        for (choice, _) in planned {
            match &choice.location {
                PathLocation::Exterior { world, x, y } => {
                    let cells = around.worlds.entry(world.clone()).or_default();
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                        }
                    }
                }
                PathLocation::Interior { cell } => {
                    if let Some(id) = reader.interior_cell(cell) {
                        around.interiors.insert(id);
                    }
                }
            }
        }
        (reader.without_own(), reader.ancestry().clone(), around)
    };
    if around.is_empty() {
        return None;
    }
    let folder = unique_folder("mod-mallet-read-back");
    std::fs::create_dir_all(&folder).ok()?;
    let file = folder.join(own);
    let written = std::fs::write(&file, bytes);
    plugins.push((own.to_owned(), file.clone()));
    let found = written
        .is_ok()
        .then(|| mallet_game_bethesda::walkways::read_plugins_with_destinations(&plugins, &around));
    // Gone again, whatever happened.
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&folder);
    let (near, destinations) = found?;
    Some(Read {
        navmeshes: near.navmeshes,
        destinations,
        ancestry,
        game,
    })
}

/// Reads the plugin of paths `bytes`, named `own`, back for every repair
/// of the kinds other than between mods that `built` carries (ADR 0118, ADR
/// 0098, ADR 0096, ADR 0051): each mesh it writes is looked for in the
/// plugin and compared with the paths the record is planned to carry, and,
/// where the setup around can be read, the places characters walk to are
/// compared with and without the plugin. Empty if the plugin has none of
/// these repairs; nothing is written anywhere but into a folder of its own
/// in the system's temporary folder, removed again.
pub(crate) fn read_back_repairs(
    scan: &ScanOptions,
    own: &str,
    bytes: &[u8],
    built: &crate::paths::BuiltPaths,
) -> Vec<RepairProof> {
    let origins: Vec<&crate::paths::Origin> = built
        .origins
        .iter()
        .filter(|origin| !origin.meshes.is_empty())
        .collect();
    if origins.is_empty() {
        return Vec::new();
    }
    let started = std::time::Instant::now();
    crate::patch_progress::report(PatchPhase::ReadBack, 0, origins.len());
    let folder = unique_folder("mod-mallet-read-back-repairs");
    let file = folder.join(own);
    let written_ok =
        std::fs::create_dir_all(&folder).is_ok() && std::fs::write(&file, bytes).is_ok();
    let (written, reach) = if written_ok {
        (
            mallet_game_bethesda::walkways::read_written(own, &file),
            read_around(scan, own, &file, &origins),
        )
    } else {
        (Vec::new(), None)
    };
    // Gone again, whatever happened.
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&folder);

    let masters = &built.plugin.masters;
    let proofs: Vec<RepairProof> = origins
        .iter()
        .enumerate()
        .map(|(at, origin)| {
            crate::patch_progress::report(PatchPhase::ReadBack, at, origins.len());
            let mut as_planned = true;
            let mut found = 0u32;
            for mesh in &origin.meshes {
                let planned = built
                    .records
                    .iter()
                    .find(|record| record.navmesh.to_string() == *mesh)
                    .and_then(|record| record.planned_shape(masters, own));
                let there = written.iter().find(|shape| shape.id.to_string() == *mesh);
                if there.is_some() {
                    found += 1;
                }
                as_planned &= matches!((&planned, there), (Some(a), Some(b)) if same_paths(a, b));
                // What the repair planned, not only what the record says: a
                // door or a link lost between the two is no repair as shown.
                if let Some(plan) = origin
                    .planned
                    .iter()
                    .find(|shape| shape.id.to_string() == *mesh)
                {
                    as_planned &= matches!(there, Some(b) if same_paths(plan, b));
                }
                // The search grid and the door flags of what is written.
                if let Some(record) = built
                    .records
                    .iter()
                    .find(|record| record.navmesh.to_string() == *mesh)
                {
                    as_planned &= record.holds_together(masters, own);
                }
            }
            let lost = reach
                .as_ref()
                .map(|read| lost_with(read, own, &origin.meshes));
            RepairProof {
                kind: origin.kind,
                key: origin.key.clone(),
                meshes: u32::try_from(origin.meshes.len()).unwrap_or(u32::MAX),
                written: found,
                as_planned,
                reach_checked: lost.is_some(),
                lost: lost.unwrap_or_default(),
            }
        })
        .collect();
    tracing::info!(
        plugin = own,
        repairs = proofs.len(),
        proven = proofs.iter().filter(|proof| proof.proven()).count(),
        reach_kept = proofs.iter().filter(|proof| proof.reach_kept()).count(),
        elapsed_ms = started.elapsed().as_millis(),
        "plugin of paths read back for its other repairs"
    );
    proofs
}

/// What is told of the paths over hidden objects of `place` when the place
/// could not be read: nothing of it is written, nothing is as planned and
/// nothing was compared. It is never proven, so the patch's list of proofs
/// shows the place instead of leaving it out as if it needed no repair.
pub(crate) fn unread_place(place: &str) -> RepairProof {
    RepairProof {
        kind: mallet_core::repair_proof::RepairKind::OverHidden,
        key: place.to_owned(),
        meshes: 0,
        written: 0,
        as_planned: false,
        reach_checked: false,
        lost: Vec::new(),
    }
}

/// The paths and the places characters walk to around the repairs of
/// `origins`, with the plugin `own` at `file` after every other plugin.
fn read_around(
    scan: &ScanOptions,
    own: &str,
    file: &std::path::Path,
    origins: &[&crate::paths::Origin],
) -> Option<Read> {
    let game = scan.game().ok()?;
    let reader = reader(scan)?;
    let (mut plugins, ancestry, around) = {
        let mut reader = reader.lock().ok()?;
        let mut around = Around::default();
        for (place, centre) in origins.iter().flat_map(|origin| &origin.at) {
            match centre {
                Some([x, y]) => {
                    let (column, row) = (
                        mallet_core::grid::cell_of(*x),
                        mallet_core::grid::cell_of(*y),
                    );
                    let cells = around.worlds.entry(place.clone()).or_default();
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            cells.insert((column.saturating_add(dx), row.saturating_add(dy)));
                        }
                    }
                }
                None => {
                    if let Some(id) = reader.interior_cell(place) {
                        around.interiors.insert(id);
                    }
                }
            }
        }
        (reader.without_own(), reader.ancestry().clone(), around)
    };
    if around.is_empty() {
        return None;
    }
    plugins.push((own.to_owned(), file.to_path_buf()));
    let (near, destinations) =
        mallet_game_bethesda::walkways::read_plugins_with_destinations(&plugins, &around);
    Some(Read {
        navmeshes: near.navmeshes,
        destinations,
        ancestry,
        game,
    })
}

/// The places characters reach with the paths of the mods and no longer
/// with the plugin `own`'s versions of `meshes`, named.
fn lost_with(read: &Read, own: &str, meshes: &[String]) -> Vec<String> {
    let mut theirs: BTreeMap<&RecordId, &NavmeshShape> = BTreeMap::new();
    for shape in read
        .navmeshes
        .iter()
        .filter(|shape| !is_paths_plugin(&shape.plugin))
    {
        theirs.insert(&shape.id, shape);
    }
    let before: Vec<NavmeshShape> = theirs
        .values()
        .map(|shape| NavmeshShape {
            used: true,
            ..(*shape).clone()
        })
        .collect();
    let after: Vec<NavmeshShape> = before
        .iter()
        .map(|shape| {
            let ours = meshes
                .iter()
                .any(|mesh| *mesh == shape.id.to_string())
                .then(|| {
                    read.navmeshes.iter().find(|written| {
                        written.id == shape.id && written.plugin.eq_ignore_ascii_case(own)
                    })
                })
                .flatten();
            ours.map_or_else(
                || shape.clone(),
                |written| NavmeshShape {
                    used: true,
                    ..written.clone()
                },
            )
        })
        .collect();
    crate::path_build::lost_between(&before, &after, &read.destinations)
}

/// What the paths as written do for one repair.
fn proof_of(read: &Read, own: &str, choice: &PathFixChoice, shapes: &[NavmeshShape]) -> PathProof {
    let mut proof = blank(choice);
    let Some(id) = crate::paths_between::navmesh_id(&choice.navmesh) else {
        return proof;
    };
    let written_of = |mesh: &RecordId| {
        read.navmeshes
            .iter()
            .find(|shape| shape.id == *mesh && shape.plugin.eq_ignore_ascii_case(own))
    };
    // Every mesh the repair writes reads back as planned.
    proof.written = shapes.iter().all(|shape| written_of(&shape.id).is_some());
    proof.as_planned = proof.written
        && shapes.iter().all(|planned| {
            written_of(&planned.id).is_some_and(|written| same_paths(planned, written))
        });
    if !proof.written {
        return proof;
    }
    // The paths as the mods make them, and as the game uses them with the
    // plugin of paths.
    let mut theirs: BTreeMap<&RecordId, &NavmeshShape> = BTreeMap::new();
    for shape in read
        .navmeshes
        .iter()
        .filter(|shape| !is_paths_plugin(&shape.plugin))
    {
        theirs.insert(&shape.id, shape);
    }
    let before: Vec<NavmeshShape> = theirs
        .values()
        .map(|shape| NavmeshShape {
            used: true,
            ..(*shape).clone()
        })
        .collect();
    // Only this repair's meshes as written: the plugin's other repairs
    // would crowd the places compared near this one.
    let after: Vec<NavmeshShape> = before
        .iter()
        .map(|shape| {
            match shapes
                .iter()
                .any(|planned| planned.id == shape.id)
                .then(|| written_of(&shape.id))
                .flatten()
            {
                Some(written) => written.clone(),
                None => shape.clone(),
            }
        })
        .collect();
    let versions: Vec<&NavmeshShape> = read
        .navmeshes
        .iter()
        .filter(|shape| shape.id == id && !is_paths_plugin(&shape.plugin))
        .collect();
    let neighbours: Vec<&NavmeshShape> = before.iter().filter(|shape| shape.id != id).collect();
    // No version of a mod to compare with: the meshes read back, but what
    // they do for the places was not looked at, and the proof says so.
    let Some(winner) = versions.last().copied() else {
        tracing::warn!(
            navmesh = choice.navmesh,
            "no version of the mesh but the plugin of paths': its places are not compared"
        );
        return proof;
    };
    let builds_on = |plugin: &str, master: &str| read.ancestry.builds_on(plugin, master);
    let official = |plugin: &str| read.game.is_official(plugin);
    let plugins = Plugins {
        builds_on: &builds_on,
        official: &official,
    };
    let connected = |door: &RecordId| {
        neighbours
            .iter()
            .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
    };
    let losers = paths_between::losers(&versions, &plugins);
    let lost_doors = paths_between::lost_doors(&versions, &losers, &connected);
    let destinations = near(&read.destinations, &winner.place, &choice.location);
    let mut found = Proof::default();
    for loser in losers.iter().filter_map(|at| versions.get(*at)) {
        found.merge(paths_lost::prove(
            loser,
            &neighbours,
            &before,
            &after,
            &destinations,
            &lost_doors,
            &choice.location,
            &plugins,
        ));
    }
    proof.restored = found.restored;
    proof.still_lost = found.still_lost;
    proof.newly_lost = u32::try_from(found.newly_lost.len()).unwrap_or(u32::MAX);
    proof.reach_checked = true;
    proof
}

/// The places characters walk to in `place` and, outside, in the cell of
/// `location` and those around it: those the diagnosis looks at.
fn near(
    destinations: &[PlacedDestination],
    place: &Place,
    location: &PathLocation,
) -> Vec<PlacedDestination> {
    destinations
        .iter()
        .filter(|destination| destination.place == *place)
        .filter(|destination| match location {
            PathLocation::Interior { .. } => true,
            PathLocation::Exterior { x, y, .. } => {
                let column = destination.position[0].div_euclid(CELL);
                let row = destination.position[1].div_euclid(CELL);
                (column - x).abs() <= 1 && (row - y).abs() <= 1
            }
        })
        .cloned()
        .collect()
}

/// Whether two versions of a mesh have the same paths: each triangle by
/// its number with the same corners, the same edges and links, and the
/// same door entries.
fn same_paths(a: &NavmeshShape, b: &NavmeshShape) -> bool {
    let corners = |shape: &NavmeshShape, triangle: &[u32; 3]| {
        triangle.map(|vertex| {
            usize::try_from(vertex)
                .ok()
                .and_then(|index| shape.vertices.get(index))
                .copied()
        })
    };
    let mut doors_a = a.doors.clone();
    let mut doors_b = b.doors.clone();
    doors_a.sort();
    doors_b.sort();
    a.triangles.len() == b.triangles.len()
        && a.triangles
            .iter()
            .zip(&b.triangles)
            .all(|(one, other)| corners(a, one) == corners(b, other))
        && a.edges == b.edges
        && doors_a == doors_b
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::navmeshes::Beyond;

    use super::*;

    fn shape() -> NavmeshShape {
        NavmeshShape {
            id: RecordId::new("skyrim.esm", 0x10),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Interior {
                cell: RecordId::new("skyrim.esm", 0x20),
            },
            place_name: None,
            vertices: vec![[0, 0, 0], [100, 0, 0], [0, 100, 0], [100, 100, 0]],
            triangles: vec![[0, 1, 2], [1, 3, 2]],
            edges: vec![
                [Beyond::Nothing, Beyond::Triangle(1), Beyond::Nothing],
                [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(0)],
            ],
            doors: vec![(0, RecordId::new("house.esp", 0x800))],
        }
    }

    fn choice() -> PathFixChoice {
        PathFixChoice {
            navmesh: "skyrim.esm:000010".to_owned(),
            location: PathLocation::Interior {
                cell: "Inn".to_owned(),
            },
            loser: "House.esp".to_owned(),
        }
    }

    const OWN: &str = "Patch - Mod Mallet Paths.esp";

    #[test]
    fn a_repair_with_no_mods_version_to_compare_with_is_not_told_as_checked() {
        // Only the plugin of paths has the mesh: it reads back as planned,
        // and nothing can be said about the places.
        let mut written = shape();
        written.plugin = OWN.to_owned();
        let read = Read {
            navmeshes: vec![written],
            destinations: Vec::new(),
            ancestry: mallet_game_bethesda::area::Ancestry::default(),
            game: mallet_game_bethesda::Game::SkyrimSe,
        };
        let proof = proof_of(&read, OWN, &choice(), &[shape()]);
        assert!(proof.written && proof.as_planned);
        assert!(!proof.reach_checked);
        assert!(!proof.proven());

        // With a mod's version beside it the places are compared.
        let mut written = shape();
        written.plugin = OWN.to_owned();
        let read = Read {
            navmeshes: vec![shape(), written],
            destinations: Vec::new(),
            ancestry: mallet_game_bethesda::area::Ancestry::default(),
            game: mallet_game_bethesda::Game::SkyrimSe,
        };
        let proof = proof_of(&read, OWN, &choice(), &[shape()]);
        assert!(proof.reach_checked);
    }

    #[test]
    fn a_place_that_could_not_be_read_is_told_and_never_proven() {
        let proof = unread_place("SyntheticWorld");
        assert_eq!(
            proof.kind,
            mallet_core::repair_proof::RepairKind::OverHidden
        );
        assert_eq!(proof.key, "SyntheticWorld");
        assert!(!proof.proven() && !proof.reach_kept() && !proof.reach_checked);
    }

    #[test]
    fn a_plugin_that_cannot_be_read_back_proves_none_of_its_repairs() {
        // No game to read: the repair the plugin carries did not read back
        // as planned (so it is left out), the one it does not carry is not
        // written, and neither is told as checked.
        let scan = ScanOptions {
            game: Some("no-such-game".to_owned()),
            ..ScanOptions::default()
        };
        let other = PathFixChoice {
            navmesh: "skyrim.esm:000011".to_owned(),
            ..choice()
        };
        let proofs = read_back(
            &scan,
            OWN,
            b"not a plugin",
            &[(choice(), vec![shape()])],
            &[choice(), other.clone()],
        );
        assert_eq!(proofs.len(), 2);
        let carried = &proofs[0];
        assert_eq!(carried.navmesh, choice().navmesh);
        assert!(carried.written && !carried.as_planned && !carried.reach_checked);
        let left = &proofs[1];
        assert_eq!(left.navmesh, other.navmesh);
        assert!(!left.written && !left.reach_checked);
        assert!(proofs.iter().all(|proof| !proof.proven()));

        // Nothing carried: only what was asked for and is not there.
        let proofs = read_back(&scan, OWN, b"", &[], &[other]);
        assert_eq!(proofs.len(), 1);
        assert!(!proofs[0].written);
    }

    #[test]
    fn a_mesh_reads_back_as_planned_only_with_the_same_paths() {
        let planned = shape();
        let mut written = shape();
        written.plugin = "Patch - Mod Mallet Paths.esp".to_owned();
        // Corners may be listed in another order; the triangles' corners
        // count.
        written.vertices = vec![[100, 100, 0], [0, 0, 0], [100, 0, 0], [0, 100, 0]];
        written.triangles = vec![[1, 2, 3], [2, 0, 3]];
        assert!(same_paths(&planned, &written));
        let mut moved = written.clone();
        moved.vertices[0] = [100, 100, 8];
        assert!(!same_paths(&planned, &moved));
        let mut unlinked = written.clone();
        unlinked.edges[0][1] = Beyond::Nothing;
        assert!(!same_paths(&planned, &unlinked));
        let mut doorless = written;
        doorless.doors.clear();
        assert!(!same_paths(&planned, &doorless));
    }

    #[test]
    fn places_around_an_outside_repair_are_those_of_its_cells() {
        let world = Place::Exterior {
            worldspace: RecordId::new("skyrim.esm", 0x3C),
        };
        let at = |x: i32, y: i32| PlacedDestination {
            id: RecordId::new("skyrim.esm", 0x900),
            plugin: "Skyrim.esm".to_owned(),
            kind: mallet_core::reach::DestinationKind::Door,
            name: None,
            spoken: false,
            place: world.clone(),
            position: [x, y, 0],
            leads_to: None,
        };
        let location = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 1,
            y: 1,
        };
        let found = near(
            &[
                at(4096, 4096),
                at(0, 12_287),
                at(-1, 4096),
                at(4096 * 3, 4096),
            ],
            &world,
            &location,
        );
        assert_eq!(found.len(), 2);
    }
}
