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
    let (near, mut destinations, swimming) = reader.navmeshes_to_repair_swimming(&around);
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
    // The world as the game has it before the patch, for what the give-back
    // may not undo: what stands where it stood, and what the patch moves or
    // hides, at its old place.
    let before: Vec<Hidden<'_>> = standing
        .iter()
        .filter(|(object, _)| !moved.contains_key(&object.id))
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .chain(
            gone.iter()
                .map(|(object, shape)| shape.hidden(object, &meshes)),
        )
        .collect();
    let result = navmesh_repair::relay_given_back(
        &near,
        &place,
        &region,
        &world,
        &left,
        &destinations,
        &swimming,
        Some(&before),
    );
    drop(before);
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
        clippy::print_stdout,
        clippy::many_single_char_names,
        clippy::format_push_string,
        clippy::unnecessary_sort_by
    )]

    use std::collections::BTreeMap;

    use mallet_analysis::walkways::Solids;
    use mallet_core::facts::RecordId;

    use crate::path_build::Made;

    use super::*;

    fn is_mod(plugin: &str) -> bool {
        let lower = plugin.to_ascii_lowercase();
        lower.contains("rift retreat") || lower.starts_with("dbm_jk")
    }

    /// One net of triangles for walking along: the meshes the game uses (a
    /// repaired mesh as the repair leaves it), the triangles cut out leading
    /// nowhere.
    struct Net<'a> {
        shapes: Vec<&'a mallet_core::facts::navmeshes::NavmeshShape>,
        removed: Vec<std::collections::BTreeSet<u32>>,
    }

    impl Net<'_> {
        fn of(made: &Made, after: bool) -> Net<'_> {
            let mut shapes = Vec::new();
            let mut removed = Vec::new();
            for (index, shape) in made.near.navmeshes.iter().enumerate() {
                if !shape.used {
                    continue;
                }
                let repaired = after
                    .then(|| {
                        made.built
                            .repair
                            .navmeshes
                            .iter()
                            .find(|mesh| mesh.navmesh == index)
                    })
                    .flatten();
                if let Some(mesh) = repaired {
                    shapes.push(&mesh.after);
                    removed.push(mesh.removed.clone());
                } else {
                    shapes.push(shape);
                    removed.push(std::collections::BTreeSet::new());
                }
            }
            if after {
                for mesh in &made.built.created {
                    shapes.push(&mesh.shape);
                    removed.push(std::collections::BTreeSet::new());
                }
            }
            Net { shapes, removed }
        }

        /// The triangles one can walk to from `start`, by mesh and number.
        fn reach(&self, start: (usize, u32)) -> HashSet<(usize, u32)> {
            use mallet_core::facts::navmeshes::Beyond;
            let by_id: HashMap<&RecordId, usize> = self
                .shapes
                .iter()
                .enumerate()
                .map(|(index, shape)| (&shape.id, index))
                .collect();
            let mut seen = HashSet::from([start]);
            let mut open = vec![start];
            while let Some((mesh, number)) = open.pop() {
                let Some(edges) = self
                    .shapes
                    .get(mesh)
                    .and_then(|shape| shape.edges.get(number as usize))
                else {
                    continue;
                };
                for beyond in edges {
                    let next = match beyond {
                        Beyond::Nothing => continue,
                        Beyond::Triangle(other) => (mesh, *other),
                        Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                            Some(found) => (*found, *triangle),
                            None => continue,
                        },
                    };
                    let cut = self
                        .removed
                        .get(next.0)
                        .is_some_and(|cut| cut.contains(&next.1));
                    if !cut && seen.insert(next) {
                        open.push(next);
                    }
                }
            }
            seen
        }

        /// Every triangle that is not cut whose middle lies over the box, by
        /// mesh and number, with the height of its middle.
        fn under(&self, inside_xy: &dyn Fn([f64; 3]) -> bool) -> Vec<((usize, u32), f64)> {
            let mut found = Vec::new();
            for (mesh, shape) in self.shapes.iter().enumerate() {
                for number in 0..shape.triangles.len() as u32 {
                    if self.removed[mesh].contains(&number) {
                        continue;
                    }
                    let Some(corners) =
                        mallet_analysis::navmesh_repair::triangle_corners(shape, number)
                    else {
                        continue;
                    };
                    let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / 3.0);
                    if inside_xy(middle) {
                        found.push(((mesh, number), middle[2]));
                    }
                }
            }
            found
        }
    }

    /// The levels of the tower, from its foot to its top in bands of 64
    /// units: how many triangles of the paths lie there before and after the
    /// relay and how many of them one can walk to from the lowest one.
    fn levels_of_the_tower(
        made: &Made,
        low: [f64; 3],
        high: [f64; 3],
        inside_xy: &dyn Fn([f64; 3]) -> bool,
    ) {
        for (label, after) in [("before the relay", false), ("after the relay", true)] {
            let net = Net::of(made, after);
            let found = net.under(inside_xy);
            let Some(foot) = found
                .iter()
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(key, height)| (*key, *height))
            else {
                println!("{label}: no paths under the footprint");
                continue;
            };
            let reached = net.reach(foot.0);
            let mut bands: BTreeMap<i64, (usize, usize)> = BTreeMap::new();
            for (key, height) in &found {
                let band = ((height - low[2]) / 64.0).floor() as i64;
                let entry = bands.entry(band).or_default();
                entry.0 += 1;
                entry.1 += usize::from(reached.contains(key));
            }
            println!(
                "{label}: {} triangles under the footprint, the lowest ({:.0} units above the tower's foot) reaches {} of them",
                found.len(),
                foot.1 - low[2],
                found
                    .iter()
                    .filter(|(key, _)| reached.contains(key))
                    .count()
            );
            println!("  tower top {:.0} units above its foot", high[2] - low[2]);
            for (band, (all, walkable)) in &bands {
                println!(
                    "  band {:>3} ({:>5} to {:>5} above the foot): {all:>4} triangles, {walkable:>4} reached from the foot",
                    band,
                    band * 64,
                    band * 64 + 64
                );
            }
        }
    }

    /// The Solitude harbour (Tamriel -16,22), read only: which triangles of
    /// the paths the plugins flag as water, and what a region laid anew over
    /// the middle of the cell does with them. Run with `cargo test -p
    /// mallet-engine --release --lib harbour_swimming -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore = "reads the real setup"]
    fn harbour_swimming() {
        let (game_dir, _) =
            mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
        let options = ScanOptions {
            game_dir: Some(game_dir),
            ..ScanOptions::default()
        };
        let (x, y) = (-16, 22);
        let mut around = Around::default();
        let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
        for dx in -1..=1 {
            for dy in -1..=1 {
                cells.insert((x + dx, y + dy));
            }
        }
        let (near, _, swimming) = {
            let reader = reader(&options).unwrap();
            let reader = reader.lock().unwrap();
            reader.navmeshes_to_repair_swimming(&around)
        };
        for (shape, water) in near.navmeshes.iter().zip(&swimming) {
            if shape.used {
                println!(
                    "{} {:?} ({}): {} triangles, {} flagged as water",
                    shape.plugin,
                    shape.id,
                    shape.place_name.as_deref().unwrap_or("?"),
                    shape.triangles.len(),
                    water.len()
                );
            }
        }
        for cell in near.ground.iter().filter(|cell| (cell.x, cell.y) == (x, y)) {
            println!("cell {},{} water surface {:?}", cell.x, cell.y, cell.water);
        }
        let centre = [
            f64::from(x) * 4096.0 + 2048.0,
            f64::from(y) * 4096.0 + 2048.0,
        ];
        let within = [
            (centre[0] - 2048.0) as i32,
            (centre[1] - 2048.0) as i32,
            (centre[0] + 2048.0) as i32,
            (centre[1] + 2048.0) as i32,
        ];
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x,
                y,
            },
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some(within),
            }),
        };
        let made = made(&options, &build, &[], &[]).unwrap();
        println!(
            "GIVE-BACK: {} of {} triangles cut in the region are given back (cut left {}, laid {})",
            made.built.given_back,
            made.built.given_back as usize + made.built.repair.removed(),
            made.built.repair.removed(),
            made.built.repair.added()
        );
        let (mut cut, mut cut_swimming) = (0, 0);
        let (mut laid, mut laid_swimming) = (0, 0);
        for repaired in &made.built.repair.navmeshes {
            let water = swimming.get(repaired.navmesh);
            cut += repaired.removed.len();
            cut_swimming += repaired
                .removed
                .iter()
                .filter(|number| water.is_some_and(|set| set.contains(number)))
                .count();
            laid += repaired.added.len();
            laid_swimming += repaired.water.len();
        }
        let check = crate::path_build::describe(&build, &made);
        println!(
            "region of the cell's middle (4,096 units square): cut {cut} (flagged water {cut_swimming}), laid {laid} (water {laid_swimming}), inside buildings {}, quality {:?}",
            check.inside_buildings, check.quality
        );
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
        println!(
            "FOOT {},{},{},{},{}",
            low[0], low[1], high[0], high[1], low[2]
        );
        let made = made(&options, &build, &[], &[]).unwrap();
        println!(
            "GIVE-BACK: {} of {} triangles cut in the region are given back (cut left {}, laid {})",
            made.built.given_back,
            made.built.given_back as usize + made.built.repair.removed(),
            made.built.repair.removed(),
            made.built.repair.added()
        );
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
        levels_of_the_tower(&made, low, high, &inside_xy);
        // How much of the footprint is solid at each height above the foot:
        // a grid of 32 by 32 columns, bands of 64 units.
        let mut solid_share = Vec::new();
        for band in 0..24 {
            let z = low[2] + f64::from(band) * 64.0 + 32.0;
            let mut inside = 0;
            for i in 0..32 {
                for j in 0..32 {
                    let x = low[0] + (high[0] - low[0]) * (f64::from(i) + 0.5) / 32.0;
                    let y = low[1] + (high[1] - low[1]) * (f64::from(j) + 0.5) / 32.0;
                    if solids.holds_point([x, y, z]) {
                        inside += 1;
                    }
                }
            }
            solid_share.push((band * 64, inside * 100 / 1024));
        }
        // The land under the footprint, as the game gives it, against the foot.
        let mut land: Vec<f64> = Vec::new();
        for cell in &made.near.ground {
            for (index, height) in cell.heights.iter().enumerate() {
                let x = f64::from(cell.x) * 4096.0 + (index % 33) as f64 * 128.0;
                let y = f64::from(cell.y) * 4096.0 + (index / 33) as f64 * 128.0;
                if x >= low[0] && x <= high[0] && y >= low[1] && y <= high[1] {
                    land.push(f64::from(*height) - low[2]);
                }
            }
        }
        land.sort_by(f64::total_cmp);
        println!(
            "land under the footprint, above the tower's foot: {} points, least {:?}, median {:?}, greatest {:?}",
            land.len(),
            land.first(),
            land.get(land.len() / 2),
            land.last()
        );
        // The same with every solid mod object of the cell, not only the tower's.
        let every: Vec<_> = pairs.iter().map(|(o, sh)| sh.hidden(o, &meshes)).collect();
        let all_solids = Solids::of(&every);
        let mut every_share = Vec::new();
        for band in 0..8 {
            let z = low[2] + f64::from(band) * 64.0 + 32.0;
            let mut inside = 0;
            for i in 0..32 {
                for j in 0..32 {
                    let x = low[0] + (high[0] - low[0]) * (f64::from(i) + 0.5) / 32.0;
                    let y = low[1] + (high[1] - low[1]) * (f64::from(j) + 0.5) / 32.0;
                    if all_solids.holds_point([x, y, z]) {
                        inside += 1;
                    }
                }
            }
            every_share.push((band * 64, inside * 100 / 1024));
        }
        println!("solid share with every mod object of the cell: {every_share:?}");
        println!(
            "solid share of the footprint (percent) by height above the foot: {solid_share:?}"
        );
        // The paths over a grid of columns of the footprint: the heights
        // (above the foot) of every triangle that covers the column.
        for (label, after) in [("before", false), ("after", true)] {
            let net = Net::of(&made, after);
            let mut triangles = Vec::new();
            for (mesh, shape) in net.shapes.iter().enumerate() {
                for number in 0..shape.triangles.len() as u32 {
                    if net.removed[mesh].contains(&number) {
                        continue;
                    }
                    if let Some(corners) =
                        mallet_analysis::navmesh_repair::triangle_corners(shape, number)
                    {
                        triangles.push(corners);
                    }
                }
            }
            println!(
                "columns of the footprint, {label} (heights above the foot of the paths over them):"
            );
            for j in (0..12).rev() {
                let mut line = String::new();
                for i in 0..12 {
                    let x = low[0] + (high[0] - low[0]) * (f64::from(i) + 0.5) / 12.0;
                    let y = low[1] + (high[1] - low[1]) * (f64::from(j) + 0.5) / 12.0;
                    let mut found: Vec<i64> = Vec::new();
                    for t in &triangles {
                        let d = (t[1][1] - t[2][1]) * (t[0][0] - t[2][0])
                            + (t[2][0] - t[1][0]) * (t[0][1] - t[2][1]);
                        if d.abs() < 1e-9 {
                            continue;
                        }
                        let a = ((t[1][1] - t[2][1]) * (x - t[2][0])
                            + (t[2][0] - t[1][0]) * (y - t[2][1]))
                            / d;
                        let b = ((t[2][1] - t[0][1]) * (x - t[2][0])
                            + (t[0][0] - t[2][0]) * (y - t[2][1]))
                            / d;
                        let c = 1.0 - a - b;
                        if a >= 0.0 && b >= 0.0 && c >= 0.0 {
                            found
                                .push((a * t[0][2] + b * t[1][2] + c * t[2][2] - low[2]).round()
                                    as i64);
                        }
                    }
                    found.sort_unstable();
                    line.push_str(&format!("{:>12}", format!("{found:?}")));
                }
                println!("{line}");
            }
        }
        // Every standing object of the cell, mod or not: which of them hold
        // the footprint at the foot's own levels (0 to 256 units above it).
        {
            let reader = reader(&options).unwrap();
            let mut reader = reader.lock().unwrap();
            let all = reader.objects("Tamriel", centre, 2048.0);
            let mut every_pair: Vec<(PlacedObject, ObjectShape)> = Vec::new();
            for object in &all {
                let shape = ObjectShape::of(&mut reader, object);
                if shape.passable || (shape.model.is_none() && shape.bounds.is_none()) {
                    continue;
                }
                if let Some(found) = placed_object(object, None) {
                    every_pair.push((found, shape));
                }
            }
            drop(reader);
            let every_meshes = crate::reach::meshes_of(&options, &every_pair).unwrap();
            let mut holders: Vec<(usize, String)> = Vec::new();
            for (object, shape) in &every_pair {
                let one = [shape.hidden(object, &every_meshes)];
                let solids_one = Solids::of(&one);
                let mut inside = 0;
                for band in 0..4 {
                    let z = low[2] + f64::from(band) * 64.0 + 32.0;
                    for i in 0..32 {
                        for j in 0..32 {
                            let x = low[0] + (high[0] - low[0]) * (f64::from(i) + 0.5) / 32.0;
                            let y = low[1] + (high[1] - low[1]) * (f64::from(j) + 0.5) / 32.0;
                            if solids_one.holds_point([x, y, z]) {
                                inside += 1;
                            }
                        }
                    }
                }
                if inside > 0 {
                    holders.push((
                        inside,
                        format!(
                            "{:?} {:?} box {} at {:?}",
                            object.plugin,
                            shape.model,
                            shape.bounds.is_some(),
                            object.position
                        ),
                    ));
                }
            }
            holders.sort_by(|a, b| b.0.cmp(&a.0));
            println!(
                "objects that hold the footprint below 256 (samples of 4096): {}",
                holders.len()
            );
            for (inside, what) in holders.iter().take(12) {
                println!("  {inside:>5} {what}");
            }
        }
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

    /// One place of the real setup, read only: lays the box
    /// `DIAG_BOX` ("west,south,east,north") of cell `DIAG_CELL` ("x,y") anew
    /// and says, for every place characters lose (and those named in
    /// `DIAG_NAMES`, separated by `;`), how far the nearest triangle of the
    /// paths before and after lies and how large the part of the new paths
    /// is that one is in; then the sizes of the parts of the new paths. Run
    /// with `cargo test -p mallet-engine --release --lib place_diagnosis --
    /// --ignored --nocapture`.
    #[test]
    #[ignore = "reads the real setup"]
    fn place_diagnosis() {
        let (Ok(cell), Ok(boxed)) = (std::env::var("DIAG_CELL"), std::env::var("DIAG_BOX")) else {
            return;
        };
        let numbers = |text: &str| -> Vec<i32> {
            text.split(',')
                .map(|part| part.trim().parse().unwrap())
                .collect()
        };
        let cell = numbers(&cell);
        let bounds = numbers(&boxed);
        let (game_dir, _) =
            mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
        let options = ScanOptions {
            game_dir: Some(game_dir),
            ..ScanOptions::default()
        };
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: cell[0],
                y: cell[1],
            },
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some([bounds[0], bounds[1], bounds[2], bounds[3]]),
            }),
        };
        let made = made(&options, &build, &[], &[]).unwrap();
        let check = crate::path_build::describe(&build, &made);
        println!(
            "taken out {} laid {} given back {} lost {:?} quality {:?}",
            check.taken_out, check.laid, made.built.given_back, check.lost, check.quality
        );
        println!(
            "lost doors of the repair: {:?}",
            made.built.repair.lost_doors
        );
        let before = Net::of(&made, false);
        let after = Net::of(&made, true);
        let parts = |net: &Net<'_>| -> Vec<HashSet<(usize, u32)>> {
            let mut seen: HashSet<(usize, u32)> = HashSet::new();
            let mut parts = Vec::new();
            for (mesh, shape) in net.shapes.iter().enumerate() {
                for number in 0..shape.triangles.len() as u32 {
                    if net.removed[mesh].contains(&number) || seen.contains(&(mesh, number)) {
                        continue;
                    }
                    let part = net.reach((mesh, number));
                    seen.extend(part.iter().copied());
                    parts.push(part);
                }
            }
            parts
        };
        let after_parts = parts(&after);
        let mut sizes: Vec<usize> = after_parts.iter().map(HashSet::len).collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        println!(
            "parts of the new paths (largest first): {:?}",
            &sizes[..sizes.len().min(12)]
        );
        let nearest = |net: &Net<'_>, at: [f64; 3]| -> Option<(f64, (usize, u32), f64)> {
            let mut best: Option<(f64, (usize, u32), f64)> = None;
            for (mesh, shape) in net.shapes.iter().enumerate() {
                for number in 0..shape.triangles.len() as u32 {
                    if net.removed[mesh].contains(&number) {
                        continue;
                    }
                    let Some(corners) =
                        mallet_analysis::navmesh_repair::triangle_corners(shape, number)
                    else {
                        continue;
                    };
                    let middle = [0, 1, 2].map(|a| corners.iter().map(|c| c[a]).sum::<f64>() / 3.0);
                    let flat = (middle[0] - at[0]).hypot(middle[1] - at[1]);
                    let off = flat.hypot(middle[2] - at[2]);
                    if best.is_none_or(|(known, _, _)| off < known) {
                        best = Some((off, (mesh, number), middle[2] - at[2]));
                    }
                }
            }
            best
        };
        let wanted = std::env::var("DIAG_NAMES").unwrap_or_default();
        for destination in &made.destinations {
            let name = destination.name.clone().unwrap_or_default();
            let listed = wanted
                .split(';')
                .any(|each| !each.is_empty() && name.contains(each))
                || (std::env::var("DIAG_DOORS").is_ok()
                    && matches!(
                        destination.kind,
                        mallet_core::reach::DestinationKind::Door
                            | mallet_core::reach::DestinationKind::MapMarker
                    )
                    && destination.position[0] >= bounds[0] - 512
                    && destination.position[0] <= bounds[2] + 512
                    && destination.position[1] >= bounds[1] - 512
                    && destination.position[1] <= bounds[3] + 512);
            if !check.lost.contains(&name) && !listed {
                continue;
            }
            let at = destination.position.map(f64::from);
            let old = nearest(&before, at);
            let new = nearest(&after, at);
            let part = new.and_then(|(_, key, _)| {
                after_parts
                    .iter()
                    .find(|part| part.contains(&key))
                    .map(HashSet::len)
            });
            println!(
                "{name} ({:?}) at {at:?}: old nearest (distance, height) {:?}, new nearest {:?}, in a part of {:?} triangles",
                destination.kind,
                old.map(|o| (o.0.round(), o.2.round())),
                new.map(|n| (n.0.round(), n.2.round())),
                part
            );
            if let Some(((_, key, _), size)) = new.zip(part)
                && size < 60
                && std::env::var("DIAG_POCKETS").is_ok()
            {
                let middle = |net: &Net<'_>, key: (usize, u32)| {
                    mallet_analysis::navmesh_repair::triangle_corners(net.shapes[key.0], key.1)
                        .map(|c| [0, 1, 2].map(|a| (c[0][a] + c[1][a] + c[2][a]) / 3.0))
                };
                let members: Vec<(usize, u32)> = after_parts
                    .iter()
                    .find(|part| part.contains(&key))
                    .map_or_else(Vec::new, |part| part.iter().copied().collect());
                for member in &members {
                    println!(
                        "    pocket {member:?} middle {:?}",
                        middle(&after, *member).map(|m| m.map(f64::round))
                    );
                    // The open edges of the pocket and the nearest corner of a laid triangle.
                    let shape = after.shapes[member.0];
                    let tri = shape.triangles[member.1 as usize];
                    for side in 0..3 {
                        if !matches!(
                            shape.edges[member.1 as usize][side],
                            mallet_core::facts::navmeshes::Beyond::Nothing
                        ) {
                            continue;
                        }
                        let ends = [tri[side], tri[(side + 1) % 3]]
                            .map(|v| shape.vertices[v as usize].map(f64::from));
                        let mut line = format!(
                            "      open edge {:?}-{:?}:",
                            ends[0].map(f64::round),
                            ends[1].map(f64::round)
                        );
                        for end in ends {
                            let mut best: Option<(f64, f64)> = None;
                            let mut note = |s: &mallet_core::facts::navmeshes::NavmeshShape, numbers: &mut dyn Iterator<Item = u32>| {
                                for n in numbers {
                                    for v in s.triangles[n as usize] {
                                        let p = s.vertices[v as usize].map(f64::from);
                                        let flat = (p[0] - end[0]).hypot(p[1] - end[1]);
                                        if best.is_none_or(|(k, _)| flat < k) {
                                            best = Some((flat, p[2] - end[2]));
                                        }
                                    }
                                }
                            };
                            for mesh in &made.built.repair.navmeshes {
                                note(&mesh.after, &mut mesh.added.iter().copied());
                            }
                            for mesh in &made.built.created {
                                note(&mesh.shape, &mut (0..mesh.shape.triangles.len() as u32));
                            }
                            line.push_str(&format!(
                                " nearest laid corner (flat, dz) {:?};",
                                best.map(|b| (b.0.round(), b.1.round()))
                            ));
                        }
                        println!("{line}");
                    }
                }
                let centre = middle(&after, key).unwrap();
                println!("    cut triangles within 500 of it:");
                for mesh in &made.built.repair.navmeshes {
                    for number in &mesh.removed {
                        if let Some(c) = mallet_analysis::navmesh_repair::triangle_corners(
                            &made.near.navmeshes[mesh.navmesh],
                            *number,
                        ) {
                            let m = [0, 1, 2].map(|a| (c[0][a] + c[1][a] + c[2][a]) / 3.0);
                            if (m[0] - centre[0]).hypot(m[1] - centre[1]) < 500.0 {
                                println!("      cut {:?}", m.map(f64::round));
                            }
                        }
                    }
                    for number in &mesh.added {
                        if let Some(c) =
                            mallet_analysis::navmesh_repair::triangle_corners(&mesh.after, *number)
                        {
                            let m = [0, 1, 2].map(|a| (c[0][a] + c[1][a] + c[2][a]) / 3.0);
                            if (m[0] - centre[0]).hypot(m[1] - centre[1]) < 500.0 {
                                println!("      laid {:?}", m.map(f64::round));
                            }
                        }
                    }
                }
            }
        }
    }
}
