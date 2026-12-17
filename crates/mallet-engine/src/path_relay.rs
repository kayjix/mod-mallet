//! The paths of a conflict region laid anew (package 2C, ADR 0119): the world
//! as it looks after the patch (the winners, hidden objects gone, moved ones
//! at their new place), and the generator's paths over a region of it, cut
//! cleanly into the paths around. Only reads; the plugin is written into the
//! patch's archive like any other repair of paths.

use std::collections::{BTreeMap, HashMap, HashSet};

use mallet_analysis::navmesh_repair::{self, REGION_MARGIN, Region};
use mallet_analysis::walkways::Hidden;
use mallet_core::ObjectRef;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_core::moves::ObjectMove;
use mallet_core::path_build::{PathBuild, PathBuildRefusal};
use mallet_core::paths_between::PathLocation;
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;
use crate::path_build::Made;
use crate::walkways::{ObjectShape, placed_object, record_id};

/// How far around the region other objects are read: what the new paths must
/// not run through and what they may lie on.
const OBJECTS_AROUND: f32 = 512.0;

/// The most other objects read around a region: their models are read.
const MOST_OBJECTS: usize = 2_500;

/// The most triangles one region may lay: more is too large to lay at once.
const MOST_LAID: usize = 12_000;

/// How far from the region, in game units, objects the patch hides or moves
/// still make the region reach them.
const NEIGHBOURS: i32 = 1_024;

/// How far around the place's cell objects are looked for: its neighbours
/// too, as a conflict may lie across a border.
const SEARCH_RADIUS: f32 = 6_144.0;

/// An object as it stands after the patch: moved and turned as the move
/// says.
fn after_move(object: &PlacedObject, each: &ObjectMove) -> PlacedObject {
    #[allow(clippy::cast_precision_loss)]
    let radians = object.rotation.map(|angle| angle as f32 / 1000.0);
    let turned = mallet_game_bethesda::moves::turned(radians, f64::from(each.turn).to_radians());
    let whole = |angle: f32| {
        #[allow(clippy::cast_possible_truncation)]
        let value = (angle * 1000.0).round() as i32;
        value
    };
    PlacedObject {
        position: [
            object.position[0].saturating_add(each.offset[0]),
            object.position[1].saturating_add(each.offset[1]),
            object.position[2].saturating_add(each.offset[2]),
        ],
        rotation: turned.map(whole),
        ..object.clone()
    }
}

/// Reads the place of `build` and lays the paths of its region anew, in the
/// world as it looks with `hidden` hidden and `moves` made.
#[allow(clippy::too_many_lines)]
pub(crate) fn made(
    options: &ScanOptions,
    build: &PathBuild,
    hidden: &[ObjectRef],
    patch_moves: &[ObjectMove],
) -> Result<Made, PathBuildRefusal> {
    let game = options.game().map_err(|_| PathBuildRefusal::NotRead)?;
    if mallet_game_bethesda::moves::plugin_format(game).is_none() {
        return Err(PathBuildRefusal::OtherGame);
    }
    let conflict: HashSet<RecordId> = build.objects.iter().map(record_id).collect();
    let hidden_ids: HashSet<RecordId> = hidden.iter().map(record_id).collect();
    let moved: HashMap<RecordId, &ObjectMove> = patch_moves
        .iter()
        .filter(|each| !each.is_still())
        .map(|each| (record_id(&each.object), each))
        .collect();
    let reader = reader(options).ok_or(PathBuildRefusal::NotRead)?;
    let mut reader = reader.lock().map_err(|_| PathBuildRefusal::NotRead)?;
    let (mut objects, cell) = match &build.location {
        PathLocation::Exterior { world, x, y } => {
            #[allow(clippy::cast_precision_loss)]
            let centre = [
                (x.saturating_mul(4096).saturating_add(2048)) as f32,
                (y.saturating_mul(4096).saturating_add(2048)) as f32,
            ];
            (reader.objects(world, centre, SEARCH_RADIUS), None)
        }
        PathLocation::Interior { cell } => {
            let id = reader
                .interior_cell(cell)
                .ok_or(PathBuildRefusal::NotRead)?;
            (reader.interior(cell), Some(id))
        }
    };
    // The objects in conflict, as the game has them, with their shapes.
    let mut mine: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    for object in objects
        .iter()
        .filter(|object| conflict.contains(&object.id))
    {
        let shape = ObjectShape::of(&mut reader, object);
        if shape.model.is_none() && shape.bounds.is_none() {
            continue;
        }
        if let Some(found) = placed_object(object, cell.as_ref()) {
            mine.push((found, shape));
        }
    }
    let within = build.relay.as_ref().and_then(|relay| relay.within);
    if mine.is_empty() && within.is_none() {
        return Err(PathBuildRefusal::NotRead);
    }
    let place = match (&build.location, &cell) {
        (PathLocation::Exterior { .. }, _) => objects
            .iter()
            .find_map(|object| object.world.clone())
            .map(|worldspace| Place::Exterior { worldspace })
            .ok_or(PathBuildRefusal::NotRead)?,
        (PathLocation::Interior { .. }, Some(cell)) => Place::Interior { cell: cell.clone() },
        (PathLocation::Interior { .. }, None) => return Err(PathBuildRefusal::NotRead),
    };
    let meshes: BTreeMap<String, ModelMesh> =
        crate::reach::meshes_of(options, &mine).ok_or(PathBuildRefusal::NotRead)?;
    // The region: where the objects in conflict stand and stood.
    let mut footprints: Vec<Hidden<'_>> = Vec::new();
    let new_places: Vec<PlacedObject> = mine
        .iter()
        .filter_map(|(object, _)| moved.get(&object.id).map(|each| after_move(object, each)))
        .collect();
    for (object, shape) in &mine {
        footprints.push(shape.hidden(object, &meshes));
    }
    let mut moved_at = new_places.iter();
    for (object, shape) in &mine {
        if moved.contains_key(&object.id)
            && let Some(now) = moved_at.next()
        {
            footprints.push(shape.hidden(now, &meshes));
        }
    }
    let from_objects = Region::of_objects(&footprints, REGION_MARGIN);
    drop(footprints);
    let from_box = within.map(|[west, south, east, north]| Region {
        min: [f64::from(west), f64::from(south)],
        max: [f64::from(east), f64::from(north)],
    });
    let region = match (from_objects, from_box) {
        (Some(one), Some(other)) => Region {
            min: [one.min[0].min(other.min[0]), one.min[1].min(other.min[1])],
            max: [one.max[0].max(other.max[0]), one.max[1].max(other.max[1])],
        },
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => return Err(PathBuildRefusal::NotRead),
    };
    // The region also takes in what the patch hides or moves close by: the
    // repair over those objects gives way to this one in the meshes it writes.
    let region = {
        let near_by = |position: [i32; 3]| {
            let margin = f64::from(NEIGHBOURS);
            let [x, y] = [f64::from(position[0]), f64::from(position[1])];
            x >= region.min[0] - margin
                && x <= region.max[0] + margin
                && y >= region.min[1] - margin
                && y <= region.max[1] + margin
        };
        let mut extra: Vec<(PlacedObject, ObjectShape)> = Vec::new();
        for object in &objects {
            let leaves = hidden_ids.contains(&object.id) || moved.contains_key(&object.id);
            if !leaves || conflict.contains(&object.id) {
                continue;
            }
            let shape = ObjectShape::of(&mut reader, object);
            if shape.model.is_none() && shape.bounds.is_none() {
                continue;
            }
            if let Some(found) = placed_object(object, cell.as_ref())
                && near_by(found.position)
            {
                extra.push((found, shape));
            }
        }
        let meshes = crate::reach::meshes_of(options, &extra).ok_or(PathBuildRefusal::NotRead)?;
        let seen: Vec<Hidden<'_>> = extra
            .iter()
            .map(|(object, shape)| shape.hidden(object, &meshes))
            .collect();
        match Region::of_objects(&seen, REGION_MARGIN) {
            Some(more) => Region {
                min: [
                    region.min[0].min(more.min[0]),
                    region.min[1].min(more.min[1]),
                ],
                max: [
                    region.max[0].max(more.max[0]),
                    region.max[1].max(more.max[1]),
                ],
            },
            None => region,
        }
    };
    // The cells the region reaches and those around them: the paths there.
    let mut around = Around::default();
    match (&build.location, &place) {
        (PathLocation::Exterior { world, .. }, Place::Exterior { .. }) => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for (x, y) in navmesh_repair::cells_of_box(
                [region.min[0] - 192.0, region.min[1] - 192.0],
                [region.max[0] + 192.0, region.max[1] + 192.0],
            ) {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                    }
                }
            }
        }
        (PathLocation::Interior { .. }, Place::Interior { cell }) => {
            around.interiors.insert(cell.clone());
        }
        _ => return Err(PathBuildRefusal::NotRead),
    }
    let (near, mut destinations) = reader.navmeshes_to_repair_with_destinations(&around);
    // Places characters go to as the patch leaves them: a hidden bed or door
    // is none, a moved one lies where it now stands.
    destinations.retain(|destination| !hidden_ids.contains(&destination.id));
    for destination in &mut destinations {
        if let Some(each) = moved.get(&destination.id) {
            for (at, by) in destination.position.iter_mut().zip(each.offset) {
                *at = at.saturating_add(by);
            }
        }
    }
    // Nearest first: when there are more objects than can be read, the ones
    // left out are the far ones, and the build is refused (see `capped`).
    let heart = [
        f64::midpoint(region.min[0], region.max[0]),
        f64::midpoint(region.min[1], region.max[1]),
    ];
    objects.sort_by(|a, b| {
        let away = |object: &mallet_game_bethesda::area::AreaObject| {
            (f64::from(object.position[0]) - heart[0])
                .hypot(f64::from(object.position[1]) - heart[1])
        };
        away(a).total_cmp(&away(b))
    });
    let mut capped = false;
    // Everything that stands in the region after the patch.
    let reaches = |position: [f32; 3]| {
        let margin = f64::from(OBJECTS_AROUND);
        let [x, y] = [f64::from(position[0]), f64::from(position[1])];
        x >= region.min[0] - margin
            && x <= region.max[0] + margin
            && y >= region.min[1] - margin
            && y <= region.max[1] + margin
    };
    let mut standing: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    // What the patch takes away: hidden objects, and moved ones where they
    // stood.
    let mut gone: Vec<(PlacedObject, ObjectShape)> = Vec::new();
    for object in &objects {
        let leaves = hidden_ids.contains(&object.id) || moved.contains_key(&object.id);
        if leaves && reaches(object.position) {
            let shape = ObjectShape::of(&mut reader, object);
            if let Some(found) = placed_object(object, cell.as_ref())
                && (shape.model.is_some() || shape.bounds.is_some())
            {
                gone.push((found, shape));
            }
        }
        if hidden_ids.contains(&object.id) {
            continue;
        }
        let is_mine = conflict.contains(&object.id);
        if !is_mine && !reaches(object.position) {
            continue;
        }
        if !is_mine && standing.len() >= MOST_OBJECTS {
            capped = true;
            continue;
        }
        let shape = ObjectShape::of(&mut reader, object);
        if shape.passable || (shape.model.is_none() && shape.bounds.is_none()) {
            continue;
        }
        let Some(found) = placed_object(object, cell.as_ref()) else {
            continue;
        };
        let found = match moved.get(&found.id) {
            Some(each) => after_move(&found, each),
            None => found,
        };
        standing.push((found, shape));
    }
    drop(reader);
    // Objects left unread would be empty space to the new paths: refuse.
    if capped {
        return Err(PathBuildRefusal::TooLarge);
    }
    let all: Vec<(PlacedObject, ObjectShape)> = standing.iter().chain(&gone).cloned().collect();
    let meshes: BTreeMap<String, ModelMesh> =
        crate::reach::meshes_of(options, &all).ok_or(PathBuildRefusal::NotRead)?;
    let world: Vec<Hidden<'_>> = standing
        .iter()
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .collect();
    let left: Vec<Hidden<'_>> = gone
        .iter()
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .collect();
    let result = navmesh_repair::relay(&near, &place, &region, &world, &left, &destinations);
    drop(world);
    drop(left);
    if result.too_large || result.repair.added() > MOST_LAID {
        return Err(PathBuildRefusal::TooLarge);
    }
    // Taking paths out and laying none is no way to lay a region anew.
    if result.repair.removed() > 0 && result.repair.added() == 0 {
        return Err(PathBuildRefusal::NothingJoins);
    }
    let mut result = result;
    crate::path_build::keep_touched(&mut result, &near, false);
    Ok(Made {
        near,
        destinations,
        around,
        built: result,
    })
}

#[cfg(test)]
mod probe {
    //! A read-only probe of the real setup: Rift Retreat (Tamriel 19,-18),
    //! the mod tower. Run with `cargo test -p mallet-engine --release
    //! rift_retreat_tower -- --ignored --nocapture`.

    #![allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        clippy::too_many_lines,
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::print_stdout
    )]

    use std::collections::BTreeMap;

    use mallet_analysis::walkways::Solids;

    use super::*;

    fn is_mod(plugin: &str) -> bool {
        let lower = plugin.to_ascii_lowercase();
        lower.contains("rift retreat") || lower.starts_with("dbm_jk")
    }

    #[test]
    #[ignore = "reads the real setup"]
    fn rift_retreat_tower() {
        let (game_dir, _) =
            mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
        let options = ScanOptions {
            game_dir: Some(game_dir),
            ..ScanOptions::default()
        };
        let location = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 19,
            y: -18,
        };
        let centre = [19.0 * 4096.0 + 2048.0, -18.0 * 4096.0 + 2048.0];
        // The mod's objects of the cell and the shapes of their models.
        let (_cell_objects, shapes, placed): (Vec<_>, Vec<_>, Vec<_>) = {
            let reader = reader(&options).unwrap();
            let mut reader = reader.lock().unwrap();
            let all = reader.objects("Tamriel", centre, 2048.0);
            let mut keep = Vec::new();
            let mut shapes = Vec::new();
            let mut placed = Vec::new();
            for object in all.iter().filter(|object| is_mod(&object.plugin)) {
                let shape = ObjectShape::of(&mut reader, object);
                if let Some(found) = placed_object(object, None)
                    && (shape.model.is_some() || shape.bounds.is_some())
                    && !shape.passable
                {
                    keep.push(object.clone());
                    shapes.push(shape);
                    placed.push(found);
                }
            }
            (keep, shapes, placed)
        };
        println!(
            "mod objects with a solid shape in the cell area: {}",
            placed.len()
        );
        let pairs: Vec<(PlacedObject, ObjectShape)> =
            placed.iter().cloned().zip(shapes.iter().cloned()).collect();
        let meshes: BTreeMap<String, ModelMesh> =
            crate::reach::meshes_of(&options, &pairs).unwrap();
        // The tower: the pieces of the mod's own models (`jkrr meshes`) that
        // stand round the silo, its shaft, stairs and top.
        let silo = [81312.0, -70307.0];
        let tower: Vec<usize> = pairs
            .iter()
            .enumerate()
            .filter(|(_, (object, shape))| {
                shape
                    .model
                    .as_ref()
                    .is_some_and(|model| model.contains("jkrr meshes"))
                    && (f64::from(object.position[0]) - silo[0])
                        .hypot(f64::from(object.position[1]) - silo[1])
                        < 400.0
            })
            .map(|(index, _)| index)
            .collect();
        println!("tower pieces: {}", tower.len());
        for index in &tower {
            println!(
                "  {:?} at {:?}",
                pairs[*index].1.model, pairs[*index].0.position
            );
        }
        let hidden: Vec<_> = tower
            .iter()
            .map(|index| pairs[*index].1.hidden(&pairs[*index].0, &meshes))
            .collect();
        let solids = Solids::of(&hidden);
        let (low, high) = solids.bounds().unwrap();
        let within = [
            low[0] as i32 - 256,
            low[1] as i32 - 256,
            high[0] as i32 + 256,
            high[1] as i32 + 256,
        ];
        let build = PathBuild {
            location: location.clone(),
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some(within),
            }),
        };
        let made = made(&options, &build, &[], &[]).unwrap();
        let inside_xy =
            |p: [f64; 3]| p[0] >= low[0] && p[0] <= high[0] && p[1] >= low[1] && p[1] <= high[1];
        // Before: the paths of the game and mods under the tower footprint.
        let mut before: BTreeMap<(String, bool), usize> = BTreeMap::new();
        for mesh in made.near.navmeshes.iter().filter(|mesh| mesh.used) {
            for (number, _) in mesh.triangles.iter().enumerate() {
                let corners =
                    mallet_analysis::navmesh_repair::triangle_corners(mesh, number as u32);
                let Some(corners) = corners else { continue };
                let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / 3.0);
                if inside_xy(middle) {
                    let inside = solids.hold_triangle(corners);
                    *before.entry((mesh.plugin.clone(), inside)).or_default() += 1;
                }
            }
        }
        println!("paths under the footprint before (plugin, inside the tower): {before:?}");
        let mut cut_inside = 0;
        let mut cut_other = 0;
        let mut cut_by: BTreeMap<String, usize> = BTreeMap::new();
        let mut levels: BTreeMap<i64, usize> = BTreeMap::new();
        for repaired in &made.built.repair.navmeshes {
            let Some(old) = made.near.navmeshes.get(repaired.navmesh) else {
                continue;
            };
            for number in &repaired.removed {
                let Some(corners) = mallet_analysis::navmesh_repair::triangle_corners(old, *number)
                else {
                    continue;
                };
                if solids.hold_triangle(corners) {
                    cut_inside += 1;
                    *cut_by.entry(old.plugin.clone()).or_default() += 1;
                } else {
                    cut_other += 1;
                }
            }
            for number in &repaired.added {
                let Some(corners) =
                    mallet_analysis::navmesh_repair::triangle_corners(&repaired.after, *number)
                else {
                    continue;
                };
                let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / 3.0);
                if inside_xy(middle) {
                    *levels
                        .entry(((middle[2] - low[2]) / 64.0).floor() as i64)
                        .or_default() += 1;
                }
            }
        }
        println!(
            "cut inside the tower {cut_inside} (by plugin {cut_by:?}), cut elsewhere {cut_other}"
        );
        println!("laid on the footprint by height (64 units above the tower foot): {levels:?}");
        let check = crate::path_build::describe(&build, &made);
        println!(
            "check: taken out {} inside buildings {} laid {} quality {:?} reached {:?} lost {:?}",
            check.taken_out,
            check.inside_buildings,
            check.laid,
            check.quality,
            check.reached,
            check.lost
        );
        let proposal = crate::relay_proposal::relay_proposal(
            &options,
            location,
            &[
                [low[0] as i32, low[1] as i32],
                [high[0] as i32, high[1] as i32],
            ],
            &[],
        )
        .unwrap();
        println!(
            "proposal: tier {:?} offer first {}",
            proposal.tier, proposal.offer_first
        );
    }
}
