//! Slits in the paths over the roads of one place, read and judged for
//! "Mallet your world" (concept v2, section 4, decision 5).
//!
//! The analysis ([`mallet_analysis::navmesh_repair`]) finds the open edges of
//! one mesh that face each other over a road and tells which slits it closes;
//! this reads what it needs of the setup: the land's texture layers for the
//! roads, the objects near the slits with the surfaces of their models, and
//! the things characters walk to or start from. Only reads.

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
/// only meshes with a hole over a road are listed.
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
        let middles: Vec<[f64; 3]> = candidates.iter().map(Slit::middle).collect();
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
                left: mallet_analysis::navmesh_repair::SlitsLeft {
                    blocked: u32::try_from(candidates.len()).unwrap_or(u32::MAX),
                    ..Default::default()
                },
                closed: Vec::new(),
            },
        };
        out.push(MeshSlits {
            id: id.clone(),
            found,
        });
    }
    out
}

/// What the slits of a place come to, with the triangles that close them to
/// draw.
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
        for slit in &mesh.found.closed {
            for triangle in slit.triangles() {
                if count.laid.len() < MOST_DRAWN {
                    count.laid.push(triangle);
                }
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
