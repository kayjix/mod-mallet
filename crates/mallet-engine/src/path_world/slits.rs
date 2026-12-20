//! Slits in the paths over the roads of one place, read and judged for
//! "Mallet your world" (concept v2, section 4, decision 5).
//!
//! The analysis ([`mallet_analysis::navmesh_repair`]) finds the open edges of
//! one mesh that face each other over a road and tells which slits it closes;
//! this reads what it needs of the setup: the land's texture layers for the
//! roads, the objects near the slits with the surfaces of their models, and
//! the things characters walk to or start from. Only reads.

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::navmesh_audit::{self, anchors_of, anchors_of_placed};
use mallet_analysis::navmesh_repair::{
    Roads, Slit, SlitContext, SlitsFound, decide_slits, slit_candidates,
};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::paths_between::PathLocation;
use mallet_core::paths_world::SlitCount;
use mallet_game_bethesda::land_textures::road_coverage;

use super::{MOST_DRAWN, OBJECTS_RADIUS, Read, shaped_objects};
use crate::ScanOptions;
use crate::area::{land_textures, reader};

/// The slits of one mesh of the place.
pub(super) struct MeshSlits {
    /// The mesh.
    pub(super) id: RecordId,
    /// Which slits are closed and why the other holes over roads are not.
    pub(super) found: SlitsFound,
}

/// The roads of the cells around the place, from the land's texture layers;
/// `None` where the place is inside, or the land or its textures cannot be
/// read, or no cell has a road.
fn roads_of(options: &ScanOptions, read: &Read) -> Option<Roads> {
    let PathLocation::Exterior { world, x, y } = &read.location else {
        return None;
    };
    let textures = land_textures(options)?;
    #[allow(clippy::cast_precision_loss)]
    let centre = [
        (x.saturating_mul(4096).saturating_add(2048)) as f32,
        (y.saturating_mul(4096).saturating_add(2048)) as f32,
    ];
    let land = {
        let reader = reader(options)?;
        let mut reader = reader.lock().ok()?;
        reader.land(world, centre, OBJECTS_RADIUS)
    };
    let mut roads = Roads::new();
    for cell in &land {
        if let Some(grid) = road_coverage(&cell.quarters, |texture| textures.is_road(texture)) {
            roads.insert((cell.x, cell.y), grid);
        }
    }
    (!roads.is_empty()).then_some(roads)
}

/// The slits over roads of every mesh of the cell, with which are closed:
/// only meshes with a hole over a road, or with open edges over one that were
/// not looked at, are listed.
pub(super) fn find(options: &ScanOptions, read: &Read) -> Vec<MeshSlits> {
    let Some(roads) = roads_of(options, read) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for id in read.cell_meshes() {
        let Some(shape) = read
            .near
            .navmeshes
            .iter()
            .find(|shape| shape.used && shape.id == id)
        else {
            continue;
        };
        let candidates = slit_candidates(shape, &roads);
        if candidates.is_empty() {
            continue;
        }
        if candidates.slits.is_empty() {
            // Nothing to judge: only edges that were not looked at.
            out.push(MeshSlits {
                id: id.clone(),
                found: SlitsFound {
                    unseen: candidates.unseen,
                    ..SlitsFound::default()
                },
            });
            continue;
        }
        let middles: Vec<[f64; 3]> = candidates.slits.iter().map(Slit::middle).collect();
        let mut anchors = anchors_of(&read.destinations, &shape.place);
        anchors.extend(anchors_of_placed(&read.anchors, &shape.place));
        let found = match shaped_objects(options, read, &middles) {
            Some(shaped) => {
                // What characters walk through (items, lights, plants) and what
                // is only drawn stops nobody.
                let hidden: Vec<Hidden<'_>> = shaped
                    .placed
                    .iter()
                    .filter(|(_, shape)| {
                        !shape.passable
                            && !shape
                                .model
                                .as_deref()
                                .is_some_and(navmesh_audit::is_drawn_only)
                    })
                    .map(|(object, shape)| shape.hidden(object, &shaped.meshes))
                    .collect();
                decide_slits(
                    shape,
                    candidates,
                    &SlitContext {
                        ground: &read.near.ground,
                        solids: &hidden,
                        anchors: &anchors,
                    },
                )
            }
            // Without the objects nothing can be told to be free of solids.
            None => SlitsFound {
                left_at: middles.clone(),
                left: mallet_analysis::navmesh_repair::SlitsLeft {
                    blocked: u32::try_from(candidates.slits.len()).unwrap_or(u32::MAX),
                    ..Default::default()
                },
                closed: Vec::new(),
                untested: 0,
                unseen: candidates.unseen,
            },
        };
        out.push(MeshSlits {
            id: id.clone(),
            found,
        });
    }
    out
}

/// Leaves out the slits the choice will not write: those of a mesh that is
/// grafted into (a mesh is written once, by the graft), and those with a side
/// that the dissolving of buried triangles removes (`dissolved`, by mesh as
/// lower case text, the numbers of the triangles). They are counted as left
/// alone, so that what a place says it closes is what the patch holds.
pub(super) fn settle(
    meshes: Vec<MeshSlits>,
    grafted: &BTreeSet<String>,
    dissolved: &BTreeMap<String, BTreeSet<u32>>,
) -> Vec<MeshSlits> {
    meshes
        .into_iter()
        .map(|mut mesh| {
            let name = mesh.id.to_string().to_lowercase();
            let none = BTreeSet::new();
            let removed = dissolved.get(&name).unwrap_or(&none);
            let all = grafted.contains(&name);
            let (kept, dropped_slits): (Vec<_>, Vec<_>) =
                mesh.found.closed.drain(..).partition(|slit| {
                    !all && !slit.sides().iter().any(|side| removed.contains(side))
                });
            mesh.found.closed = kept;
            let dropped = dropped_slits.len();
            let dropped_at: Vec<[f64; 3]> = dropped_slits.iter().map(Slit::middle).collect();
            mesh.found.left_at.extend(dropped_at.iter().copied());
            mesh.found.left.blocked = mesh
                .found
                .left
                .blocked
                .saturating_add(u32::try_from(dropped).unwrap_or(u32::MAX));
            mesh
        })
        .collect()
}

/// A coordinate in whole game units.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f64) -> i32 {
    // Coordinates of a mesh came from whole numbers; the clamp only keeps a damaged value from overflowing.
    value.round().clamp(-2.0e9, 2.0e9) as i32
}

/// What the slits of a place come to, with the triangles that close them to
/// draw. A slit is drawn whole or not at all.
pub(super) fn count_of(meshes: &[MeshSlits]) -> SlitCount {
    let mut count = SlitCount::default();
    for mesh in meshes {
        let left = mesh.found.left;
        count.closed = count
            .closed
            .saturating_add(u32::try_from(mesh.found.closed.len()).unwrap_or(u32::MAX));
        count.left_wide = count.left_wide.saturating_add(left.wide);
        count.left_water = count.left_water.saturating_add(left.water);
        count.left_door = count.left_door.saturating_add(left.door);
        count.left_anchor = count.left_anchor.saturating_add(left.anchor);
        count.left_blocked = count.left_blocked.saturating_add(left.blocked);
        count.unseen_edges = count.unseen_edges.saturating_add(mesh.found.unseen);
        for at in &mesh.found.left_at {
            if count.left_at.len() < MOST_DRAWN {
                count.left_at.push(at.map(whole));
            }
        }
        for slit in &mesh.found.closed {
            let triangles = slit.triangles();
            if count.laid.len().saturating_add(triangles.len()) <= MOST_DRAWN {
                count.laid.extend(triangles);
            }
        }
    }
    count
}

/// A read-only probe of the real setup: `cargo test -p mallet-engine --release
/// --lib slits_probe -- --ignored --nocapture`. `PROBE_CELLS=x,y;x,y` names
/// the cells (else every cell of Tamriel with a road, up to `PROBE_MAX`, the
/// most roady first); nothing is written.
#[cfg(test)]
mod probe {
    #![allow(
        clippy::pedantic,
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::print_stdout,
        clippy::too_many_lines
    )]

    use super::*;
    use crate::path_world::read_place;

    fn options() -> ScanOptions {
        let (game_dir, _) =
            mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
        ScanOptions {
            game_dir: Some(game_dir),
            ..ScanOptions::default()
        }
    }

    /// The cells of Tamriel with a road, the roadiest first.
    fn road_cells(options: &ScanOptions) -> Vec<(i32, i32, u32)> {
        let textures = land_textures(options).unwrap();
        let reader = reader(options).unwrap();
        let mut reader = reader.lock().unwrap();
        let land = reader.land("Tamriel", [0.0, 0.0], 4096.0 * 90.0);
        let mut cells: Vec<(i32, i32, u32)> = land
            .iter()
            .filter_map(|cell| {
                let grid = road_coverage(&cell.quarters, |texture| textures.is_road(texture))?;
                let strong = grid.iter().filter(|share| **share >= 128).count();
                Some((cell.x, cell.y, u32::try_from(strong).unwrap()))
            })
            .collect();
        cells.sort_by_key(|(x, y, strong)| (std::cmp::Reverse(*strong), *x, *y));
        cells
    }

    #[test]
    #[ignore = "reads the real setup"]
    fn slits_probe() {
        let options = options();
        let cells: Vec<(i32, i32, u32)> = match std::env::var("PROBE_CELLS") {
            Ok(list) => list
                .split(';')
                .filter_map(|cell| {
                    let (x, y) = cell.split_once(',')?;
                    Some((x.trim().parse().ok()?, y.trim().parse().ok()?, 0))
                })
                .collect(),
            Err(_) => {
                let mut all = road_cells(&options);
                println!("cells of Tamriel with a road: {}", all.len());
                if std::env::var("PROBE_TOUCHED").is_ok() {
                    use crate::world::setup::SetupReader;
                    use crate::world::snapshot::PlaceKey;
                    use crate::world::source::{CellChoice, WorldReader, WorldScope};
                    let mut scope = WorldScope::default();
                    scope.places.insert(
                        PlaceKey::World("Tamriel".to_owned()),
                        CellChoice::TouchedByMods,
                    );
                    let mut reader = SetupReader::new(&options).unwrap();
                    let snapshot = reader.read(&scope);
                    let touched = snapshot
                        .places
                        .get(&PlaceKey::World("Tamriel".to_owned()))
                        .map(|place| place.scope.clone())
                        .unwrap_or_default();
                    println!("cells of Tamriel touched by mods: {}", touched.len());
                    all.retain(|(x, y, _)| touched.contains(&(*x, *y)));
                    println!("of them with a road: {}", all.len());
                }
                let most: usize = std::env::var("PROBE_MAX")
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(30);
                all.into_iter().take(most).collect()
            }
        };
        let mut surveyed = (0u32, 0u32, 0u32);
        let (mut closed, mut left, mut total) =
            (0u32, mallet_core::paths_world::SlitCount::default(), 0u32);
        for (x, y, strong) in cells {
            let location = PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x,
                y,
            };
            let started = std::time::Instant::now();
            let Some(read) = read_place(&options, &location) else {
                println!("{x},{y}: not read");
                continue;
            };
            let read_ms = started.elapsed().as_millis();
            let found = find(&options, &read);
            if let Some(roads) = roads_of(&options, &read) {
                for id in read.cell_meshes() {
                    if let Some(shape) = read
                        .near
                        .navmeshes
                        .iter()
                        .find(|shape| shape.used && shape.id == id)
                    {
                        let survey = mallet_analysis::navmesh_repair::survey_slits(shape, &roads);
                        surveyed.0 += survey.open;
                        surveyed.1 += survey.in_slits;
                        surveyed.2 += survey.in_wide_holes;
                    }
                }
            }
            let count = count_of(&found);
            closed += count.closed;
            left.left_wide += count.left_wide;
            left.left_water += count.left_water;
            left.left_door += count.left_door;
            left.left_anchor += count.left_anchor;
            left.left_blocked += count.left_blocked;
            total += 1;
            println!(
                "{x},{y} road points {strong}: closed {} left {} (wide {} water {} door {} anchor {} blocked {}) read {read_ms} ms slits {} ms",
                count.closed,
                count.left(),
                count.left_wide,
                count.left_water,
                count.left_door,
                count.left_anchor,
                count.left_blocked,
                started.elapsed().as_millis() - read_ms,
            );
            for mesh in &found {
                if mesh.found.untested > 0 || mesh.found.unseen > 0 {
                    println!(
                        "   {}: {} slits too large to test closely, {} open edges not looked at",
                        mesh.id, mesh.found.untested, mesh.found.unseen
                    );
                }
                for slit in &mesh.found.closed {
                    let middle = slit.middle();
                    println!(
                        "   closed: width {:.0} at {:.0},{:.0},{:.0} with {} triangles",
                        slit.width(),
                        middle[0],
                        middle[1],
                        middle[2],
                        slit.triangles().len()
                    );
                    println!("      {:?}", slit.triangles());
                }
            }
        }
        println!(
            "open edges over roads {}, in slits of at most 160: {}, in wider holes: {}",
            surveyed.0, surveyed.1, surveyed.2
        );
        println!(
            "{total} cells: closed {closed}, left {} (wide {} water {} door {} anchor {} blocked {})",
            left.left(),
            left.left_wide,
            left.left_water,
            left.left_door,
            left.left_anchor,
            left.left_blocked
        );
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use mallet_analysis::navmesh_repair::SlitContext;
    use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
    use mallet_core::facts::objects::Place;

    use super::*;

    fn world() -> RecordId {
        RecordId::new("skyrim.esm", 0x3C)
    }

    fn mesh_id() -> RecordId {
        RecordId::new("skyrim.esm", 0x20)
    }

    /// Two blocks of two triangles with a slit of 100 units between them.
    fn found() -> MeshSlits {
        use Beyond::{Nothing, Triangle};
        let shape = NavmeshShape {
            id: mesh_id(),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: world(),
            },
            place_name: None,
            vertices: vec![
                [0, 0, 0],
                [1000, 0, 0],
                [1000, 500, 0],
                [0, 500, 0],
                [1100, 0, 0],
                [2100, 0, 0],
                [2100, 500, 0],
                [1100, 500, 0],
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6], [4, 6, 7]],
            edges: vec![
                [Nothing, Nothing, Triangle(1)],
                [Triangle(0), Nothing, Nothing],
                [Nothing, Nothing, Triangle(3)],
                [Triangle(2), Nothing, Nothing],
            ],
            doors: Vec::new(),
        };
        let mut roads = Roads::new();
        roads.insert((0, 0), vec![255; 33 * 33]);
        let ground = vec![GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![0; 33 * 33],
            water: None,
        }];
        let candidates = slit_candidates(&shape, &roads);
        let found = decide_slits(
            &shape,
            candidates,
            &SlitContext {
                ground: &ground,
                solids: &[],
                anchors: &[],
            },
        );
        MeshSlits {
            id: mesh_id(),
            found,
        }
    }

    #[test]
    fn a_slit_of_a_grafted_or_dissolved_mesh_is_not_counted_as_closed() {
        let name = mesh_id().to_string().to_lowercase();
        let none = BTreeMap::new();
        let kept = settle(vec![found()], &BTreeSet::new(), &none);
        let count = count_of(&kept);
        assert_eq!((count.closed, count.laid.len(), count.left()), (1, 2, 0));

        // The mesh is written by a graft: its slit is left and told so.
        let grafted = BTreeSet::from([name.clone()]);
        let count = count_of(&settle(vec![found()], &grafted, &none));
        assert_eq!(
            (count.closed, count.laid.len(), count.left_blocked),
            (0, 0, 1)
        );

        // The dissolving takes a triangle the slit hangs on.
        let side = *found().found.closed[0].sides().first().unwrap();
        let dissolved = BTreeMap::from([(name.clone(), BTreeSet::from([side]))]);
        let count = count_of(&settle(vec![found()], &BTreeSet::new(), &dissolved));
        assert_eq!((count.closed, count.left_blocked), (0, 1));

        // Another triangle of the mesh going leaves the slit alone.
        let other = BTreeMap::from([(name, BTreeSet::from([99]))]);
        assert_eq!(
            count_of(&settle(vec![found()], &BTreeSet::new(), &other)).closed,
            1
        );
    }
}
