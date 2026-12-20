//! "Mallet your world", first milestone, the engine side: who placed what
//! in a place and whose navigation mesh serves it, the triangles that lie
//! buried, and the two repairs that only use means that exist already:
//! dissolving buried triangles (the cut of ADR 0052) and grafting an earlier
//! mod's paths back into a mesh a later mod overrode for no reason (ADR
//! 0114), the latter only where the override is preventive and its restored
//! triangles run through no object or hole the override respected.
//!
//! Everything here reads; the records are written by [`crate::paths`] and
//! read back and proved by [`crate::paths_proof`], as every repair is. A
//! choice carries the fingerprint of the place: written again, the plugin
//! of paths refuses it if the place reads otherwise by then.

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::navmesh_audit::{Reason, anchors_of_placed};
use mallet_analysis::paths_between::Plugins;
use mallet_analysis::paths_buried::floating;
use mallet_analysis::paths_buried::parts::{PartMesh, dead_parts};
use mallet_analysis::paths_buried::{self, Buried, Protection};
use mallet_analysis::paths_provenance::{self, MeshInput};
use mallet_analysis::walkways::Hidden;
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{
    Beyond, NavmeshShape, NearHidden, PlacedAnchor, PlacedDestination,
};
use mallet_core::facts::objects::PlacedObject;
use mallet_core::paths_between::{PathFix, PathFixChoice, PathFixRefusal, PathLocation, PathStack};
use mallet_core::paths_world::{
    BuriedCount, OverrideClass, PathProvenance, PlaceCase, PlaceProvenance, ProtectedCount,
    ProtectedReason, WORLD_VERSION, WorldCheck, WorldChoice, WorldGraft, WorldStep, place_key,
};
use mallet_core::repair_proof::RepairKind;
use mallet_core::walkway_repair::{PathRefusal, PathRepairs, RefusedPath};
use mallet_core::world_module::WorldStyle;
use mallet_game_bethesda::area::AreaObject;
use mallet_game_bethesda::navmesh_records::{NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;
use crate::walkways::{ObjectShape, placed_object};

mod slits;
mod thorough;

#[cfg(test)]
mod dead_probe;

/// How far around the middle of the cell objects are read, in game units:
/// the cell and the eight around it.
const OBJECTS_RADIUS: f32 = 6144.0;

/// How far from a triangle that may be dissolved an object must stand for
/// its model to be read, in game units.
const OBJECTS_NEAR: f64 = 512.0;

/// The most objects whose models are read to tell what carries buried
/// triangles.
const MOST_OBJECTS: usize = 1500;

/// A place as it was read: the meshes and the land of the cell and those
/// around it, the places characters walk to, and the objects.
struct Read {
    location: PathLocation,
    near: NearHidden,
    destinations: Vec<PlacedDestination>,
    /// What no cut may come close to: activators, where characters start,
    /// markers.
    anchors: Vec<PlacedAnchor>,
    around: Around,
    ancestry: mallet_game_bethesda::area::Ancestry,
    objects: Vec<AreaObject>,
    /// The interior cell's identity, inside.
    cell: Option<RecordId>,
    game: mallet_game_bethesda::Game,
}

/// Reads the place `location`: the cell and, outside, those around it.
fn read_place(options: &ScanOptions, location: &PathLocation) -> Option<Read> {
    read_place_wide(options, location, 1)
}

/// The cells read around a place that has buried paths a link alone holds
/// back: a dead part that crosses cell borders is found within this many
/// cells of the place.
const WINDOW: i32 = 2;

/// Reads the place `location`, outside with the cells within `radius` cells
/// around it.
fn read_place_wide(options: &ScanOptions, location: &PathLocation, radius: i32) -> Option<Read> {
    let game = options.game().ok()?;
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut around = Around::default();
    let (cell, objects) = match location {
        PathLocation::Exterior { world, x, y } => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for dx in -radius..=radius {
                for dy in -radius..=radius {
                    cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let centre = [
                (x.saturating_mul(4096).saturating_add(2048)) as f32,
                (y.saturating_mul(4096).saturating_add(2048)) as f32,
            ];
            let wider = radius.saturating_sub(1).max(0);
            // Beyond the cells of a wide read, what stands just outside it still
            // carries the paths at its edge.
            #[allow(clippy::cast_possible_truncation)]
            let edge = if wider > 0 { OBJECTS_NEAR as f32 } else { 0.0 };
            #[allow(clippy::cast_precision_loss)]
            let reach = OBJECTS_RADIUS + (wider * 4096) as f32 + edge;
            let objects = reader.objects(world, centre, reach);
            (None, objects)
        }
        PathLocation::Interior { cell } => {
            let id = reader.interior_cell(cell)?;
            around.interiors.insert(id.clone());
            (Some(id), reader.interior(cell))
        }
    };
    let (near, destinations, anchors) = reader.navmeshes_to_repair_anchored(&around);
    let ancestry = reader.ancestry().clone();
    drop(reader);
    Some(Read {
        location: location.clone(),
        near,
        destinations,
        anchors,
        around,
        ancestry,
        objects,
        cell,
        game,
    })
}

impl Read {
    /// The meshes that lie in the cell itself, by identity, in the order
    /// their versions were read.
    fn cell_meshes(&self) -> Vec<RecordId> {
        let mut found: Vec<RecordId> = Vec::new();
        for shape in &self.near.navmeshes {
            let here = shape
                .place_name
                .as_deref()
                .and_then(PathLocation::parse)
                .is_some_and(|at| same_place(&at, &self.location));
            if here && !found.contains(&shape.id) {
                found.push(shape.id.clone());
            }
        }
        found
    }

    /// Every version of the mesh `id`, in load order.
    fn versions(&self, id: &RecordId) -> Vec<&NavmeshShape> {
        self.near
            .navmeshes
            .iter()
            .filter(|shape| shape.id == *id)
            .collect()
    }

    /// The versions the game uses around, other than the mesh `id`.
    fn neighbours(&self, id: &RecordId) -> Vec<&NavmeshShape> {
        self.near
            .navmeshes
            .iter()
            .filter(|shape| shape.used && shape.id != *id)
            .collect()
    }

    /// The versions the game uses.
    fn used(&self) -> Vec<NavmeshShape> {
        self.near
            .navmeshes
            .iter()
            .filter(|shape| shape.used)
            .cloned()
            .collect()
    }
}

/// Whether two locations are the same cell (the worldspace's case aside).
fn same_place(a: &PathLocation, b: &PathLocation) -> bool {
    match (a, b) {
        (
            PathLocation::Exterior { world, x, y },
            PathLocation::Exterior {
                world: other,
                x: ox,
                y: oy,
            },
        ) => world.eq_ignore_ascii_case(other) && x == ox && y == oy,
        (PathLocation::Interior { cell }, PathLocation::Interior { cell: other }) => {
            cell.eq_ignore_ascii_case(other)
        }
        _ => false,
    }
}

/// A fingerprint of everything the place's checks look at (concept, section
/// 7): the plugin names in lower case and the hash of each version of each
/// mesh, taken as sets so that a new load order with the same winners does
/// not change it, the winner of each mesh, the land, the objects, the places
/// characters walk to, and the version of the rules. 64 bits of FNV-1a, in
/// hexadecimal: stable from one version of Mod Mallet to the next.
#[allow(clippy::too_many_lines)]
fn fingerprint(read: &Read) -> String {
    let mut all = Fnv::new();
    all.number(u64::from(WORLD_VERSION));
    let mut versions: BTreeSet<(String, String, u64, bool)> = BTreeSet::new();
    for shape in &read.near.navmeshes {
        let mut each = Fnv::new();
        shape_hash(&mut each, shape);
        versions.insert((
            shape.id.plugin.to_lowercase(),
            format!("{:08x}", shape.id.local_id),
            each.finish(),
            false,
        ));
        if shape.used {
            versions.insert((
                shape.id.plugin.to_lowercase(),
                format!("{:08x}", shape.id.local_id),
                u64::from(fnv_str(&shape.plugin.to_lowercase())),
                true,
            ));
        }
    }
    for (plugin, local, hash, winner) in &versions {
        all.text(plugin);
        all.text(local);
        all.number(*hash);
        all.number(u64::from(*winner));
    }
    // The plugin of each version, by mesh: with whom it is named.
    let mut owners: BTreeSet<(String, String)> = BTreeSet::new();
    for shape in &read.near.navmeshes {
        owners.insert((
            format!(
                "{}:{:08x}",
                shape.id.plugin.to_lowercase(),
                shape.id.local_id
            ),
            shape.plugin.to_lowercase(),
        ));
    }
    for (mesh, plugin) in &owners {
        all.text(mesh);
        all.text(plugin);
    }
    for cell in &read.near.ground {
        all.int(cell.x);
        all.int(cell.y);
        for height in &cell.heights {
            all.int(*height);
        }
    }
    let destinations: BTreeSet<String> = read
        .destinations
        .iter()
        .map(|destination| {
            format!(
                "{}:{:08x}:{}:{:?}",
                destination.id.plugin.to_lowercase(),
                destination.id.local_id,
                destination.plugin.to_lowercase(),
                destination.position
            )
        })
        .collect();
    for line in &destinations {
        all.text(line);
    }
    let anchors: BTreeSet<String> = read
        .anchors
        .iter()
        .map(|anchor| {
            format!(
                "{}:{:08x}:{}:{:?}:{:?}:{:?}",
                anchor.id.plugin.to_lowercase(),
                anchor.id.local_id,
                anchor.plugin.to_lowercase(),
                anchor.kind,
                anchor.position,
                anchor.extent
            )
        })
        .collect();
    for line in &anchors {
        all.text(line);
    }
    let objects: BTreeSet<String> = read
        .objects
        .iter()
        .map(|object| {
            format!(
                "{}:{:08x}:{}:{:?}:{:?}:{}",
                object.id.plugin.to_lowercase(),
                object.id.local_id,
                object.plugin.to_lowercase(),
                object.position.map(f32::to_bits),
                object.rotation.map(f32::to_bits),
                object.scale.to_bits()
            )
        })
        .collect();
    for line in &objects {
        all.text(line);
    }
    format!("{:016x}", all.finish())
}

/// The corners, triangles, edges and doors of a version.
fn shape_hash(hash: &mut Fnv, shape: &NavmeshShape) {
    for vertex in &shape.vertices {
        for value in vertex {
            hash.int(*value);
        }
    }
    for triangle in &shape.triangles {
        for corner in triangle {
            hash.number(u64::from(*corner));
        }
    }
    for edges in &shape.edges {
        for edge in edges {
            match edge {
                Beyond::Nothing => hash.number(0),
                Beyond::Triangle(number) => hash.number(1 + (u64::from(*number) << 4)),
                Beyond::Link { navmesh, triangle } => {
                    hash.number(2 + (u64::from(*triangle) << 4));
                    hash.text(&navmesh.plugin.to_lowercase());
                    hash.number(u64::from(navmesh.local_id));
                }
            }
        }
    }
    let mut doors = shape.doors.clone();
    doors.sort();
    for (triangle, door) in doors {
        hash.number(u64::from(triangle));
        hash.text(&door.plugin.to_lowercase());
        hash.number(u64::from(door.local_id));
    }
}

/// 64-bit FNV-1a, which does not change between versions of Rust the way
/// the standard library's hashers may.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn int(&mut self, value: i32) {
        self.bytes(&value.to_le_bytes());
    }

    fn number(&mut self, value: u64) {
        self.bytes(&value.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
        self.bytes(&[0xff]);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

/// 32-bit FNV-1a of `text`.
fn fnv_str(text: &str) -> u32 {
    let mut hash = 0x811c_9dc5u32;
    for byte in text.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// A refusal as "Mallet your world" tells it: where the later mod's version
/// of a mesh really changes the paths, that is the reason, not that both mods
/// changed them each their own way (which says nothing about what to do).
fn world_reason(reason: PathFixRefusal) -> PathFixRefusal {
    match reason {
        PathFixRefusal::WinnerChanged => PathFixRefusal::OverrideChangesPaths,
        other => other,
    }
}

/// A graft's fix as the world module tells it ([`world_reason`]).
fn in_the_world(fix: PathFix) -> PathFix {
    match fix {
        PathFix::Refused { reason } => PathFix::Refused {
            reason: world_reason(reason),
        },
        other => other,
    }
}

/// How many triangles are left alone for each reason, strongest reason
/// first.
fn protected_by(refused: &[(u32, Reason)]) -> Vec<ProtectedCount> {
    let mut told: BTreeMap<ProtectedReason, u32> = BTreeMap::new();
    for (_, reason) in refused {
        let count = told.entry(reason.told()).or_insert(0);
        *count = count.saturating_add(1);
    }
    told.into_iter()
        .map(|(reason, triangles)| ProtectedCount { reason, triangles })
        .collect()
}

/// The positions of the places characters walk to, to keep paths near.
fn protection_points(destinations: &[PlacedDestination]) -> Vec<[f64; 3]> {
    destinations
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect()
}

/// How many triangles of a repair are handed to the window to draw.
const MOST_DRAWN: usize = 600;

/// The corners of the triangles `numbers` of `shape`, to draw: at most
/// [`MOST_DRAWN`]; triangles with a corner that does not exist are skipped.
fn cut_corners(shape: Option<&NavmeshShape>, numbers: &[u32]) -> Vec<[[i32; 3]; 3]> {
    let Some(shape) = shape else {
        return Vec::new();
    };
    numbers
        .iter()
        .filter_map(|number| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            let at = |corner: u32| shape.vertices.get(usize::try_from(corner).ok()?).copied();
            Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
        })
        .take(MOST_DRAWN)
        .collect()
}

/// The triangles the dissolving takes out, by mesh (its name in lower case).
fn dissolved_by_mesh(
    buried: &[(BuriedCount, RecordId, Vec<u32>)],
) -> BTreeMap<String, BTreeSet<u32>> {
    buried
        .iter()
        .filter(|(_, _, taken)| !taken.is_empty())
        .map(|(_, id, taken)| {
            (
                id.to_string().to_lowercase(),
                taken.iter().copied().collect(),
            )
        })
        .collect()
}

/// What the check found in the meshes of a place.
struct Judged {
    /// The meshes of the cell: what lies buried in each, the identity of
    /// the mesh and the triangles to dissolve.
    meshes: Vec<(BuriedCount, RecordId, Vec<u32>)>,
    /// Every triangle of the dead parts that were found around the place, by
    /// mesh (only where the place has buried paths that a link alone holds
    /// back): the edges of other meshes that lead into them change with the
    /// cut, and are no change of live paths.
    dead: BTreeMap<RecordId, BTreeSet<u32>>,
    /// The triangles of the cell's meshes that lie not far under dry ground
    /// with no other paths and are left alone for it, less those the game's
    /// own version of the mesh has the same: the ground the thorough style
    /// lays anew.
    serving: BTreeMap<RecordId, BTreeSet<u32>>,
}

/// The place `location` as it is read and judged: the cell and the cells
/// around it, and, where a link alone keeps buried triangles of the cell
/// back, the wider window of [`WINDOW`] cells, so that a dead part that
/// crosses the border of the cell is cut whole. The read is the one the
/// judgement was made on: its fingerprint is the one a choice carries.
fn judge(options: &ScanOptions, location: &PathLocation) -> Option<(Read, Judged)> {
    let read = read_place(options, location)?;
    let narrow = judge_in(options, &read, false);
    if !narrow.waiting || !matches!(location, PathLocation::Exterior { .. }) {
        return Some((read, narrow.judged));
    }
    let wide = read_place_wide(options, location, WINDOW)?;
    let judged = judge_in(options, &wide, true).judged;
    Some((wide, judged))
}

/// A judgement and whether buried triangles of the cell wait for a link
/// across a border to be seen through.
struct Outcome {
    judged: Judged,
    waiting: bool,
}

/// Which of the cell's meshes have triangles to dissolve, and what becomes
/// of the buried ones: by mesh, the counts and the triangles to dissolve.
/// With `window` every mesh of the read is judged and the dead parts of them
/// all are found ([`paths_buried::parts::dead_parts`]); a triangle only a
/// link kept is then cut where its far side is cut too.
#[allow(clippy::too_many_lines)]
fn judge_in(options: &ScanOptions, read: &Read, window: bool) -> Outcome {
    let points = protection_points(&read.destinations);
    let used = read.used();
    let own = read.cell_meshes();
    let mut founds: Vec<(usize, Buried)> = Vec::new();
    // What hangs in the air, by mesh: how many, and how many could not be
    // judged.
    let mut in_the_air: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    for (index, shape) in read.near.navmeshes.iter().enumerate() {
        if !shape.used || !(window || own.contains(&shape.id)) {
            continue;
        }
        // What the game's paths hang on in the mesh's place: its own
        // places, and what is placed there that is no destination.
        let anchors = anchors_of_placed(&read.anchors, &shape.place);
        let protection = Protection {
            points: &points,
            anchors: &anchors,
        };
        let mut found = paths_buried::buried(&read.near, index, &[], &protection);
        if found.buried > 0 {
            // Which of them an object carries is known only with the
            // models of the objects near them.
            // Where they cannot all be read, nothing of the mesh is cut.
            found = with_objects(options, read, index, &found, &protection)
                .unwrap_or_else(|| found.held_back());
        }
        // Paths in the air that nothing holds: asked with the large objects
        // around, which hold what stands on a mountain or a wall.
        // The game's own version is never cut, so its objects are not read.
        let hanging = if read.game.is_official(&shape.plugin) {
            Vec::new()
        } else {
            floating::hanging(&read.near, index)
        };
        if !hanging.is_empty() {
            match floating_with_objects(options, read, index, &hanging, &protection) {
                Some(air) => {
                    floating::merge(&mut found, &air);
                    in_the_air.insert(index, (air.floating, 0));
                }
                None => {
                    in_the_air.insert(index, (0, hanging.len()));
                }
            }
        }
        // Nets on the sea floor are for swimming and never cut, nor freed by a
        // link: asked last, of everything that may be cut or wait to be.
        floating::swim_guard(&read.near, index, &mut found);
        founds.push((index, found));
    }
    let waiting = founds.iter().any(|(index, found)| {
        !found.pending.is_empty()
            && read
                .near
                .navmeshes
                .get(*index)
                .is_some_and(|shape| own.contains(&shape.id))
    });
    let parts = window.then(|| {
        let list: Vec<PartMesh<'_>> = founds
            .iter()
            .filter_map(|(index, found)| {
                Some(PartMesh {
                    shape: read.near.navmeshes.get(*index)?,
                    buried: found,
                })
            })
            .collect();
        dead_parts(&list)
    });
    let count = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
    let mut meshes = Vec::new();
    let mut serving: BTreeMap<RecordId, BTreeSet<u32>> = BTreeMap::new();
    for id in own {
        let Some((index, found)) = founds.iter().find(|(index, _)| {
            read.near
                .navmeshes
                .get(*index)
                .is_some_and(|shape| shape.id == id)
        }) else {
            continue;
        };
        let (candidates, freed): (Vec<u32>, BTreeSet<u32>) = match &parts {
            Some(parts) => (
                parts
                    .cut
                    .get(&id)
                    .map_or_default(|set| set.iter().copied().collect()),
                parts.freed.get(&id).cloned().unwrap_or_default(),
            ),
            None => (found.candidates.clone(), BTreeSet::new()),
        };
        let refused: Vec<(u32, Reason)> = found
            .refused
            .iter()
            .filter(|(number, _)| !freed.contains(number))
            .copied()
            .collect();
        let paths_buried::Dissolvable {
            taken,
            needed,
            unproved,
        } = paths_buried::dissolvable(&used, &id, &candidates, &read.destinations);
        let mods_own = not_the_games(read, &id, &found.serving);
        if !mods_own.is_empty() {
            serving.insert(id.clone(), mods_own);
        }
        meshes.push((
            BuriedCount {
                navmesh: id.to_string(),
                triangles: count(found.triangles),
                buried: count(found.buried),
                carried: count(found.carried),
                uncertain: count(
                    found
                        .uncertain
                        .saturating_add(in_the_air.get(index).map_or(0, |air| air.1)),
                ),
                floating: count(in_the_air.get(index).map_or(0, |air| air.0)),
                protected: count(found.protected.saturating_sub(freed.len())),
                protected_by: protected_by(&refused),
                needed: count(needed),
                unproved: count(unproved),
                dissolved: count(taken.len()),
                cut: cut_corners(read.near.navmeshes.get(*index), &taken),
            },
            id,
            taken,
        ));
    }
    Outcome {
        judged: Judged {
            meshes,
            dead: parts.map_or_default(|parts| parts.cut),
            serving,
        },
        waiting,
    }
}

/// Of the triangles `numbers` of the version of the mesh `id` that the game
/// uses, those the last version of the game's own plugins does not have with
/// the same corners: what a mod laid or moved. A mesh the game does not have
/// is a mod's as a whole.
fn not_the_games(read: &Read, id: &RecordId, numbers: &[u32]) -> BTreeSet<u32> {
    let versions = read.versions(id);
    let Some(used) = versions.iter().find(|shape| shape.used) else {
        return BTreeSet::new();
    };
    let corners_of = |shape: &NavmeshShape, triangle: &[u32; 3]| {
        let mut corners = [[0i32; 3]; 3];
        for (slot, index) in corners.iter_mut().zip(triangle) {
            *slot = *shape.vertices.get(usize::try_from(*index).ok()?)?;
        }
        corners.sort_unstable();
        Some(corners)
    };
    let games: BTreeSet<[[i32; 3]; 3]> = versions
        .iter()
        .rfind(|shape| read.game.is_official(&shape.plugin))
        .into_iter()
        .flat_map(|shape| {
            shape
                .triangles
                .iter()
                .filter_map(|triangle| corners_of(shape, triangle))
        })
        .collect();
    numbers
        .iter()
        .copied()
        .filter(|number| {
            usize::try_from(*number)
                .ok()
                .and_then(|at| used.triangles.get(at))
                .and_then(|triangle| corners_of(used, triangle))
                .is_some_and(|corners| !games.contains(&corners))
        })
        .collect()
}

/// The buried triangles of the mesh at `index` with the models of the
/// objects near the first pass's candidates (and those a link alone holds
/// back) read.
fn with_objects(
    options: &ScanOptions,
    read: &Read,
    index: usize,
    first: &Buried,
    protection: &Protection<'_>,
) -> Option<Buried> {
    let shape = read.near.navmeshes.get(index)?;
    let middles: Vec<[f64; 3]> = first
        .candidates
        .iter()
        .chain(&first.pending)
        .chain(&first.serving)
        .filter_map(|number| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            let at = |vertex: u32| {
                shape
                    .vertices
                    .get(usize::try_from(vertex).ok()?)
                    .map(|corner| corner.map(f64::from))
            };
            let (a, b, c) = (at(corners[0])?, at(corners[1])?, at(corners[2])?);
            Some([
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ])
        })
        .collect();
    let shaped = shaped_objects(options, read, &middles)?;
    let hidden: Vec<Hidden<'_>> = shaped
        .placed
        .iter()
        .map(|(object, shape)| shape.hidden(object, &shaped.meshes))
        .collect();
    Some(paths_buried::buried(&read.near, index, &hidden, protection))
}

/// The most objects whose models are read to tell what holds paths in the
/// air; where more stand around, nothing is judged.
const MOST_HOLDING_OBJECTS: usize = 4000;

/// Whether a model may hold paths: no plant, tree, clutter, weapon, armour,
/// light, effect or creature does.
fn can_hold(model: &str) -> bool {
    !mallet_analysis::navmesh_audit::is_drawn_only(model)
        && ![
            "meshes/plants/",
            "meshes/landscape/plants/",
            "meshes/landscape/trees/",
            "meshes/clutter/",
            "meshes/weapons/",
            "meshes/armor/",
            "meshes/effects/",
            "meshes/lights/",
            "meshes/actors/",
        ]
        .iter()
        .any(|prefix| model.starts_with(prefix))
}

/// The triangles `hanging` of the mesh at `index` as they stand with the
/// objects around them asked: held by one, or in the air for good, and cut
/// or left alone as buried ones are. `None` where the objects could not all
/// be read: nothing is cut for a guess.
fn floating_with_objects(
    options: &ScanOptions,
    read: &Read,
    index: usize,
    hanging: &[u32],
    protection: &Protection<'_>,
) -> Option<floating::Floating> {
    let shape = read.near.navmeshes.get(index)?;
    let middles: Vec<[f64; 3]> = hanging
        .iter()
        .filter_map(|number| {
            let corners = shape.triangles.get(usize::try_from(*number).ok()?)?;
            let at = |vertex: u32| {
                shape
                    .vertices
                    .get(usize::try_from(vertex).ok()?)
                    .map(|corner| corner.map(f64::from))
            };
            let (a, b, c) = (at(corners[0])?, at(corners[1])?, at(corners[2])?);
            Some([
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ])
        })
        .collect();
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut placed = Vec::new();
    for object in &read.objects {
        let at = object.position.map(f64::from);
        if !middles
            .iter()
            .any(|middle| (middle[0] - at[0]).hypot(middle[1] - at[1]) <= floating::HELD_LOOKS)
        {
            continue;
        }
        let shape = ObjectShape::of(&mut reader, object);
        if shape.passable
            || shape.model.as_deref().is_some_and(|model| !can_hold(model))
            || (shape.model.is_none() && shape.bounds.is_none())
        {
            continue;
        }
        if placed.len() >= MOST_HOLDING_OBJECTS {
            return None;
        }
        if let Some(object) = placed_object(object, read.cell.as_ref()) {
            placed.push((object, shape));
        }
    }
    drop(reader);
    let meshes = crate::reach::meshes_of(options, &placed)?;
    let hidden: Vec<Hidden<'_>> = placed
        .iter()
        .map(|(object, shape)| shape.hidden(object, &meshes))
        .collect();
    let game = read.game;
    Some(floating::floating(
        &read.near,
        index,
        &hidden,
        protection,
        &|plugin| game.is_official(plugin),
    ))
}

/// Objects with their shapes, and the models read.
struct Shaped {
    placed: Vec<(PlacedObject, ObjectShape)>,
    meshes: BTreeMap<String, ModelMesh>,
}

/// The objects within [`OBJECTS_NEAR`] of any of `middles`, with their
/// shapes and models. `None` where they cannot be read, or where there are
/// more than [`MOST_OBJECTS`] of them: what a part of them would say is a
/// guess.
fn shaped_objects(options: &ScanOptions, read: &Read, middles: &[[f64; 3]]) -> Option<Shaped> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut placed = Vec::new();
    for object in &read.objects {
        let at = object.position.map(f64::from);
        let near = middles
            .iter()
            .any(|middle| (middle[0] - at[0]).hypot(middle[1] - at[1]) <= OBJECTS_NEAR);
        if !near {
            continue;
        }
        let shape = ObjectShape::of(&mut reader, object);
        if shape.model.is_none() && shape.bounds.is_none() {
            continue;
        }
        if let Some(object) = placed_object(object, read.cell.as_ref()) {
            if placed.len() >= MOST_OBJECTS {
                tracing::info!(
                    place = place_key(&read.location),
                    "more objects near buried paths than are read: nothing of the mesh is cut"
                );
                return None;
            }
            placed.push((object, shape));
        }
    }
    drop(reader);
    let meshes = crate::reach::meshes_of(options, &placed)?;
    Some(Shaped { placed, meshes })
}

/// Who placed what in the place `location`, whose meshes serve it, and what
/// each mod's override of a mesh is for; `stacks` are the places where two
/// plugins' meshes lie over each other (the scan's `path_stacks`), of which
/// those at `location` are told too. `None` if the setup or the cell
/// cannot be read.
pub fn world_provenance(
    options: &ScanOptions,
    location: &PathLocation,
    stacks: &[PathStack],
) -> Option<PlaceProvenance> {
    let read = read_place(options, location)?;
    Some(provenance_of(&read, stacks))
}

fn provenance_of(read: &Read, stacks: &[PathStack]) -> PlaceProvenance {
    let builds_on = |plugin: &str, master: &str| read.ancestry.builds_on(plugin, master);
    let official = |plugin: &str| read.game.is_official(plugin);
    let plugins = Plugins {
        builds_on: &builds_on,
        official: &official,
    };
    let mut meshes = Vec::new();
    for id in read.cell_meshes() {
        let versions = read.versions(&id);
        let neighbours = read.neighbours(&id);
        let connected = |door: &RecordId| {
            neighbours
                .iter()
                .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
        };
        let Some(winner) = versions.last() else {
            continue;
        };
        let name = winner.plugin.to_lowercase();
        let winner_objects: Vec<[f64; 3]> = read
            .objects
            .iter()
            .filter(|object| {
                object.plugin.eq_ignore_ascii_case(&name)
                    || object.id.plugin.eq_ignore_ascii_case(&name)
            })
            .map(|object| object.position.map(f64::from))
            .collect();
        let found = paths_provenance::provenance(&MeshInput {
            versions: &versions,
            neighbours: &neighbours,
            destinations: &read.destinations,
            location: &read.location,
            winner_objects: &winner_objects,
            plugins: &plugins,
            connected: &connected,
        });
        meshes.extend(found);
    }
    let used = read.used();
    let here: Vec<mallet_core::paths_world::StackProvenance> = stacks
        .iter()
        .filter(|stack| same_place(&stack.location, &read.location))
        .map(|stack| {
            let triangles: Vec<[[i32; 3]; 3]> = stack
                .first_triangles
                .iter()
                .chain(&stack.second_triangles)
                .copied()
                .collect();
            paths_provenance::stack_provenance(
                &used,
                &read.destinations,
                &stack.first,
                &stack.second,
                stack.game,
                &triangles,
            )
        })
        .collect();
    let between = meshes.iter().any(|mesh| mesh.class.is_some());
    let case = match (between, !here.is_empty()) {
        (true, true) => PlaceCase::Both,
        (true, false) => PlaceCase::BetweenMods,
        (false, true) => PlaceCase::Stacked,
        (false, false) => PlaceCase::Neither,
    };
    PlaceProvenance {
        location: read.location.clone(),
        placed: paths_provenance::placers(&read.destinations),
        meshes,
        stacks: here,
        case,
    }
}

/// The refusal told for an override that is not preventive: the later mod's
/// version lays paths of its own (or both versions serve something), so
/// bringing the earlier paths back would undo what it built. Nothing is
/// checked or grafted; the place is told so that it is not left out of the
/// list.
fn refused_override(mesh: &PathProvenance) -> Option<WorldGraft> {
    let class = mesh
        .class
        .filter(|class| *class != OverrideClass::Preventive)?;
    Some(WorldGraft {
        navmesh: mesh.navmesh.clone(),
        class,
        removed: Vec::new(),
        added: Vec::new(),
        fix: PathFix::Refused {
            reason: PathFixRefusal::OverrideChangesPaths,
        },
    })
}

/// What the place `location` offers: the provenance, the buried triangles,
/// the graft of every preventive override that passes the obstacle check and
/// the proof on the paths around, and the choice that makes them. Only reads;
/// a graft takes a few seconds each. `None` if the setup or the cell cannot
/// be read.
pub fn world_check(
    options: &ScanOptions,
    location: &PathLocation,
    stacks: &[PathStack],
) -> Option<WorldCheck> {
    world_check_in(options, location, stacks, WorldStyle::Minimal)
}

/// [`world_check`] in a `style`: the thorough one also checks laying the
/// ground the cut leaves bare anew (a few seconds more where there is any),
/// and offers it as a step of the choice where it loses no place characters
/// reach and is rated good or okay.
pub fn world_check_in(
    options: &ScanOptions,
    location: &PathLocation,
    stacks: &[PathStack],
    style: WorldStyle,
) -> Option<WorldCheck> {
    let started = std::time::Instant::now();
    let (read, judged) = judge(options, location)?;
    let relay = (style == WorldStyle::Thorough
        && (!judged.serving.is_empty()
            || judged
                .meshes
                .iter()
                .any(|(count, _, _)| count.dissolved > 0)))
    .then(|| thorough::relay_for(options, &read, &judged))
    .flatten();
    let provenance = provenance_of(&read, stacks);
    let buried = judged.meshes;
    let mut grafts = Vec::new();
    for mesh in &provenance.meshes {
        if let Some(refused) = refused_override(mesh) {
            grafts.push(refused);
            continue;
        }
        if mesh.class != Some(OverrideClass::Preventive) {
            continue;
        }
        let Some(check) =
            crate::paths_between::path_fix_with(options, &mesh.navmesh, location, true)
        else {
            continue;
        };
        grafts.push(WorldGraft {
            navmesh: mesh.navmesh.clone(),
            class: OverrideClass::Preventive,
            removed: check.removed.iter().take(MOST_DRAWN).copied().collect(),
            added: check.added.iter().take(MOST_DRAWN).copied().collect(),
            fix: in_the_world(check.fix),
        });
    }
    let fingerprint = fingerprint(&read);
    let grafted: BTreeSet<String> = grafts
        .iter()
        .map(|graft| graft.navmesh.to_lowercase())
        .collect();
    let slit_meshes = slits::settle(
        slits::find(options, &read),
        &grafted,
        &dissolved_by_mesh(&buried),
    );
    let slit_count = slits::count_of(&slit_meshes);
    let mut steps = Vec::new();
    if buried.iter().any(|(count, _, _)| count.dissolved > 0) {
        steps.push(WorldStep::Dissolve);
    }
    if slit_count.closed > 0 {
        steps.push(WorldStep::Slits {
            closed: slit_count.closed,
        });
    }
    for graft in &grafts {
        if let PathFix::Graft { loser, .. } = &graft.fix {
            steps.push(WorldStep::Graft {
                navmesh: graft.navmesh.clone(),
                loser: loser.clone(),
            });
        }
    }
    // The region laid anew is a step only where it passes its own check.
    let relay = relay.map(|(proposal, within)| {
        if thorough::worth_laying(&proposal) {
            steps.push(WorldStep::Relay { within });
        }
        proposal
    });
    let choice = (!steps.is_empty()).then(|| WorldChoice {
        location: location.clone(),
        fingerprint: fingerprint.clone(),
        steps,
    });
    tracing::info!(
        place = place_key(location),
        meshes = provenance.meshes.len(),
        stacks = provenance.stacks.len(),
        buried = buried.iter().map(|(count, _, _)| count.buried).sum::<u32>(),
        dissolved = buried
            .iter()
            .map(|(count, _, _)| count.dissolved)
            .sum::<u32>(),
        grafts = grafts.len(),
        slits_closed = slit_count.closed,
        slits_left = slit_count.left(),
        elapsed_ms = started.elapsed().as_millis(),
        "checked a place for Mallet your world"
    );
    Some(WorldCheck {
        location: location.clone(),
        fingerprint,
        provenance,
        buried: buried.into_iter().map(|(count, _, _)| count).collect(),
        grafts,
        slits: slit_count,
        relay,
        choice,
    })
}

/// What lies buried in the eight cells around `location` and can be cut
/// out: one check per cell that has triangles to dissolve, with the buried
/// triangles of its meshes and the choice that only dissolves them; the
/// provenance, grafts and slits of those cells are not looked at. The view
/// of a place shows the cells around it too, so that "cut out what lies
/// buried here" means what is seen there: each cell keeps its own choice,
/// fingerprint and proof. Empty inside, and where nothing around is buried.
/// Only reads; about a second a cell.
pub fn world_buried_around(options: &ScanOptions, location: &PathLocation) -> Vec<WorldCheck> {
    let PathLocation::Exterior { world, x, y } = location else {
        return Vec::new();
    };
    let started = std::time::Instant::now();
    let mut found = Vec::new();
    for dx in -1..=1 {
        for dy in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            let beside = PathLocation::Exterior {
                world: world.clone(),
                x: x.saturating_add(dx),
                y: y.saturating_add(dy),
            };
            let Some((read, judged)) = judge(options, &beside) else {
                continue;
            };
            let buried = judged.meshes;
            if !buried.iter().any(|(count, _, _)| count.dissolved > 0) {
                continue;
            }
            let fingerprint = fingerprint(&read);
            found.push(WorldCheck {
                location: beside.clone(),
                fingerprint: fingerprint.clone(),
                provenance: PlaceProvenance {
                    location: beside.clone(),
                    placed: Vec::new(),
                    meshes: Vec::new(),
                    stacks: Vec::new(),
                    case: PlaceCase::Neither,
                },
                buried: buried.into_iter().map(|(count, _, _)| count).collect(),
                grafts: Vec::new(),
                slits: mallet_core::paths_world::SlitCount::default(),
                relay: None,
                choice: Some(WorldChoice {
                    location: beside,
                    fingerprint,
                    steps: vec![WorldStep::Dissolve],
                }),
            });
        }
    }
    tracing::info!(
        place = place_key(location),
        cells = found.len(),
        dissolved = found
            .iter()
            .flat_map(|check| &check.buried)
            .map(|count| count.dissolved)
            .sum::<u32>(),
        elapsed_ms = started.elapsed().as_millis(),
        "looked for buried paths in the cells around a place"
    );
    found
}

/// One record a choice writes: the record, the mesh as planned, to read back
/// and prove, and, where the choice only cuts buried triangles out of the
/// mesh, their numbers. A region laid anew that writes the same mesh makes
/// that cut in its own version of it ([`add_world_records`]).
pub(crate) type WorldRecord = (NavmeshRecord, NavmeshShape, Option<BTreeSet<u32>>);

/// The records `choice` writes; or why none is written. The place is read
/// again and refused as changed where its fingerprint is not the one the
/// choice carries.
pub(crate) fn world_records(
    options: &ScanOptions,
    choice: &WorldChoice,
) -> Result<Vec<WorldRecord>, PathFixRefusal> {
    let (read, judged) = judge(options, &choice.location).ok_or(PathFixRefusal::NotRead)?;
    if fingerprint(&read) != choice.fingerprint {
        return Err(PathFixRefusal::SetupChanged);
    }
    let mut records: Vec<WorldRecord> = Vec::new();
    let grafted: BTreeSet<String> = choice
        .steps
        .iter()
        .filter_map(|step| match step {
            WorldStep::Graft { navmesh, .. } => Some(navmesh.to_lowercase()),
            WorldStep::Dissolve | WorldStep::Slits { .. } | WorldStep::Relay { .. } => None,
        })
        .collect();
    // The slits are found again, and the place is refused as changed where
    // the number is not the one the choice was made with.
    let slit_meshes = match choice.steps.iter().find_map(|step| match step {
        WorldStep::Slits { closed } => Some(*closed),
        _ => None,
    }) {
        Some(closed) => {
            let dissolved = if choice.steps.contains(&WorldStep::Dissolve) {
                dissolved_by_mesh(&judged.meshes)
            } else {
                BTreeMap::new()
            };
            let found = slits::settle(slits::find(options, &read), &grafted, &dissolved);
            if slits::count_of(&found).closed != closed {
                return Err(PathFixRefusal::SetupChanged);
            }
            found
        }
        None => Vec::new(),
    };
    for step in &choice.steps {
        match step {
            WorldStep::Graft { navmesh, loser } => {
                // Only a preventive override is grafted into; the class is
                // told again from the place as it reads now.
                let class = provenance_of(&read, &[])
                    .meshes
                    .iter()
                    .find(|mesh| mesh.navmesh.eq_ignore_ascii_case(navmesh))
                    .and_then(|mesh| mesh.class);
                if class != Some(OverrideClass::Preventive) {
                    return Err(PathFixRefusal::OverrideChangesPaths);
                }
                let found = crate::paths_between::record_for_with(
                    options,
                    &PathFixChoice {
                        navmesh: navmesh.clone(),
                        location: choice.location.clone(),
                        loser: loser.clone(),
                    },
                    true,
                )
                .map_err(world_reason)?;
                for (record, shape) in found {
                    add_record(&mut records, record, shape, None)?;
                }
            }
            WorldStep::Dissolve => {
                for (record, shape, cut) in
                    dissolve_records(options, &read, &judged, &grafted, &slit_meshes)?
                {
                    add_record(&mut records, record, shape, cut)?;
                }
            }
            // The slits are made after the loop, with what the other steps write;
            // the region is a repair of its own kind, made by the patch with this
            // place's cut in its version of the meshes ([`relay_builds`]).
            WorldStep::Slits { .. } | WorldStep::Relay { .. } => {}
        }
    }
    for (record, shape) in slit_records(options, &read, &grafted, &slit_meshes, &records)? {
        add_record(&mut records, record, shape, None)?;
    }
    // A choice that only lays a region anew writes nothing itself.
    let lays = choice
        .steps
        .iter()
        .any(|step| matches!(step, WorldStep::Relay { .. }));
    if records.is_empty() && !lays {
        return Err(PathFixRefusal::NothingLost);
    }
    Ok(records)
}

/// The regions laid anew that the choices of places ask for
/// ([`WorldStep::Relay`]), as the builds of the patch: a place whose choice
/// was refused (its key is among `refused`) lays nothing, and a region the
/// patch lays anyway (the same key among `repairs.builds`) is not made twice.
/// The patch writes them with its other regions, after the places, so that a
/// region makes the cut of the places in its meshes.
pub(crate) fn relay_builds(
    repairs: &PathRepairs,
    refused: &[RefusedPath],
) -> Vec<mallet_core::path_build::PathBuild> {
    let mut found: Vec<mallet_core::path_build::PathBuild> = Vec::new();
    for choice in &repairs.world {
        let key = place_key(&choice.location);
        if refused.iter().any(|known| known.navmesh == key) {
            continue;
        }
        for step in &choice.steps {
            let WorldStep::Relay { within } = step else {
                continue;
            };
            let build = mallet_core::path_build::PathBuild {
                location: choice.location.clone(),
                plugin: String::new(),
                objects: Vec::new(),
                relay: Some(mallet_core::path_build::PathRelay {
                    within: Some(*within),
                    ..mallet_core::path_build::PathRelay::default()
                }),
            };
            if !repairs
                .builds
                .iter()
                .any(|known| known.key() == build.key())
                && !found.iter().any(|known| known.key() == build.key())
            {
                found.push(build);
            }
        }
    }
    found
}

/// Adds a record unless the choice writes that mesh already: a mesh is
/// written once, and a second record for it is refused with
/// [`PathFixRefusal::NeighbourTaken`], which refuses the choice.
fn add_record(
    records: &mut Vec<WorldRecord>,
    record: NavmeshRecord,
    shape: NavmeshShape,
    cut: Option<BTreeSet<u32>>,
) -> Result<(), PathFixRefusal> {
    if records
        .iter()
        .any(|(known, _, _)| known.navmesh == record.navmesh)
    {
        return Err(PathFixRefusal::NeighbourTaken);
    }
    records.push((record, shape, cut));
    Ok(())
}

/// The records that dissolve the buried triangles of every mesh of the cell
/// that has some, except the meshes in `grafted` (a mesh is written once; it
/// is looked at again the next time). Refused where cutting would change
/// another mesh. The slits of `slit_meshes` are closed in the same mesh;
/// a mesh that is only cut comes with the numbers of the triangles cut.
fn dissolve_records(
    options: &ScanOptions,
    read: &Read,
    judged: &Judged,
    grafted: &BTreeSet<String>,
    slit_meshes: &[slits::MeshSlits],
) -> Result<Vec<WorldRecord>, PathFixRefusal> {
    let used = read.used();
    let reader = reader(options).ok_or(PathFixRefusal::NotRead)?;
    let reader = reader.lock().map_err(|_| PathFixRefusal::NotRead)?;
    let mut out = Vec::new();
    for (count, id, taken) in &judged.meshes {
        if taken.is_empty() || grafted.contains(&count.navmesh.to_lowercase()) {
            continue;
        }
        let id = id.clone();
        let taken = taken.clone();
        // A mesh that is not among the paths read cannot be cut: told, not
        // written as if nothing had changed.
        let after = paths_buried::dissolved(&used, &id, &taken).ok_or(PathFixRefusal::NotRead)?;
        // Nothing but this mesh changes: what hangs on other meshes is
        // protected, so a neighbour that changes is a surprise. What leads
        // from a dead part of another mesh into this one is that part's own,
        // and is cut with it.
        let changed = after
            .iter()
            .filter(|shape| shape.id != id)
            .filter(|shape| {
                let dead = judged.dead.get(&shape.id);
                used.iter()
                    .find(|before| before.id == shape.id)
                    .is_none_or(|before| {
                        before.edges.len() != shape.edges.len()
                            || before.edges.iter().zip(&shape.edges).zip(0u32..).any(
                                |((was, now), number)| {
                                    was != now && !dead.is_some_and(|dead| dead.contains(&number))
                                },
                            )
                    })
            })
            .count();
        if changed > 0 {
            return Err(PathFixRefusal::LinksWouldBreak {
                count: u32::try_from(changed).unwrap_or(u32::MAX),
            });
        }
        let (Some(before), Some(planned)) = (
            used.iter().find(|shape| shape.id == id),
            after.iter().find(|shape| shape.id == id),
        ) else {
            continue;
        };
        let removed: BTreeSet<u32> = taken.iter().copied().collect();
        let empty = BTreeSet::new();
        let mut planned = planned.clone();
        if let Some(mesh) = slit_meshes.iter().find(|mesh| mesh.id == id) {
            mallet_analysis::navmesh_repair::lay_slits(&mut planned, &removed, &mesh.found.closed);
        }
        // Only cut: no triangle was laid into it for a slit.
        let only_cut = planned.triangles.len() == before.triangles.len();
        let record = reader
            .navmesh_records(
                &read.around,
                &[Repaired {
                    before,
                    after: &planned,
                    removed: &removed,
                    water: &empty,
                }],
            )
            .into_iter()
            .next()
            .ok_or(PathFixRefusal::NotCopied)?;
        out.push((record, planned, only_cut.then_some(removed)));
    }
    Ok(out)
}

/// The records that close the slits of the meshes of `slit_meshes` that no
/// other step of the choice writes (`written`) and that are not grafted into.
fn slit_records(
    options: &ScanOptions,
    read: &Read,
    grafted: &BTreeSet<String>,
    slit_meshes: &[slits::MeshSlits],
    written: &[WorldRecord],
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    let todo: Vec<&slits::MeshSlits> = slit_meshes
        .iter()
        .filter(|mesh| {
            !mesh.found.closed.is_empty()
                && !grafted.contains(&mesh.id.to_string().to_lowercase())
                && !written
                    .iter()
                    .any(|(record, _, _)| record.navmesh.to_string() == mesh.id.to_string())
        })
        .collect();
    if todo.is_empty() {
        return Ok(Vec::new());
    }
    let used = read.used();
    let reader = reader(options).ok_or(PathFixRefusal::NotRead)?;
    let reader = reader.lock().map_err(|_| PathFixRefusal::NotRead)?;
    let mut out = Vec::new();
    for mesh in todo {
        let Some(before) = used.iter().find(|shape| shape.id == mesh.id) else {
            continue;
        };
        let mut planned = before.clone();
        let removed = BTreeSet::new();
        mallet_analysis::navmesh_repair::lay_slits(&mut planned, &removed, &mesh.found.closed);
        if planned.triangles.len() == before.triangles.len() {
            continue;
        }
        let record = reader
            .navmesh_records(
                &read.around,
                &[Repaired {
                    before,
                    after: &planned,
                    removed: &removed,
                    water: &removed,
                }],
            )
            .into_iter()
            .next()
            .ok_or(PathFixRefusal::NotCopied)?;
        out.push((record, planned));
    }
    Ok(out)
}

/// What the places of "Mallet your world" only cut out of meshes, for a
/// region laid anew in the same patch: a mesh is written once, so the
/// region makes the cut in its own version of the mesh.
#[derive(Default)]
pub(crate) struct WorldCuts {
    /// By mesh, the triangles to cut.
    pub(crate) by_mesh: BTreeMap<String, BTreeSet<u32>>,
    /// The places whose meshes another repair holds already (the paths a
    /// move carries, or those repaired over a hidden object) and that only
    /// cut: they are written if a region laid anew replaces that repair.
    waiting: Vec<WaitingPlace>,
}

/// A place whose cut waits for a region laid anew to make it.
struct WaitingPlace {
    key: String,
    meshes: Vec<String>,
    at: (String, Option<[f32; 2]>),
}

/// Where a place lies, as the proof names it.
fn at_of(location: &PathLocation) -> (String, Option<[f32; 2]>) {
    let (place, centre) = location.place_and_centre();
    (
        place.to_owned(),
        centre.map(|[x, y]| {
            #[allow(clippy::cast_precision_loss)]
            [x as f32, y as f32]
        }),
    )
}

/// Adds the records of the places of `repairs` the user chose to `records`,
/// each place's meshes and the repair's key in `origins` for the read-back
/// proof; a place whose records are not written is named in `refused` by its
/// key, with the reason. A mesh another repair of the patch writes refuses
/// the place whole; this runs before the paths to build, which check their
/// own meshes against the records of this choice, so the order is safe both
/// ways. `cuts` gets, by mesh, the triangles a place only cuts out of it:
/// a region laid anew that writes the same mesh makes that cut in its own
/// version, so that the mesh is written once with both and neither repair
/// pushes the other out of the patch. A place that only cuts and whose
/// meshes are held by the paths a move carries, or by a repair over a
/// hidden object, waits for such a region ([`settle_waiting`]).
pub(crate) fn add_world_records(
    options: &ScanOptions,
    repairs: &PathRepairs,
    records: &mut BTreeMap<String, NavmeshRecord>,
    refused: &mut Vec<RefusedPath>,
    origins: &mut Vec<crate::paths::Origin>,
    cuts: &mut WorldCuts,
) {
    for choice in &repairs.world {
        let key = place_key(&choice.location);
        let found = match world_records(options, choice) {
            Ok(found) => found,
            Err(reason) => {
                refuse(refused, key, reason);
                continue;
            }
        };
        if found.is_empty() {
            // The place only lays a region anew: that is the patch's region,
            // proved as one ([`relay_builds`]).
            continue;
        }
        let meshes: Vec<String> = found
            .iter()
            .map(|(record, _, _)| record.navmesh.to_string())
            .collect();
        if meshes.iter().any(|mesh| records.contains_key(mesh)) {
            // Every mesh of the place is only cut, and held by a repair that
            // a region laid anew replaces: the region makes the cut.
            let waits = found.iter().all(|(record, _, cut)| {
                let mesh = record.navmesh.to_string();
                cut.is_some()
                    && records.contains_key(&mesh)
                    && origins.iter().any(|origin| {
                        matches!(origin.kind, RepairKind::OverHidden | RepairKind::Carried)
                            && origin.meshes.contains(&mesh)
                    })
            });
            if waits {
                for (record, _, cut) in found {
                    if let Some(cut) = cut {
                        cuts.by_mesh.insert(record.navmesh.to_string(), cut);
                    }
                }
                cuts.waiting.push(WaitingPlace {
                    key,
                    meshes,
                    at: at_of(&choice.location),
                });
            } else {
                refuse(refused, key, PathFixRefusal::RepairedOverHidden);
            }
            continue;
        }
        origins.push(crate::paths::Origin {
            kind: RepairKind::World,
            key,
            planned: found.iter().map(|(_, shape, _)| shape.clone()).collect(),
            meshes,
            at: vec![at_of(&choice.location)],
        });
        for (record, _, cut) in found {
            if let Some(cut) = cut {
                cuts.by_mesh.insert(record.navmesh.to_string(), cut);
            }
            records.insert(record.navmesh.to_string(), record);
        }
    }
}

/// Names a place that is not written, with why.
fn refuse(refused: &mut Vec<RefusedPath>, key: String, reason: PathFixRefusal) {
    tracing::info!(
        place = key,
        ?reason,
        "place of Mallet your world not written"
    );
    refused.push(RefusedPath {
        navmesh: key,
        reason: PathRefusal::Between { reason },
    });
}

/// Settles the places whose cut waited for a region laid anew, once the
/// regions are made: a place every mesh of which a region now writes (with
/// the cut in it) is in the patch, proved against the region's version; any
/// other is refused, as its meshes are another repair's.
pub(crate) fn settle_waiting(
    cuts: WorldCuts,
    refused: &mut Vec<RefusedPath>,
    origins: &mut Vec<crate::paths::Origin>,
) {
    for place in cuts.waiting {
        let planned: Vec<NavmeshShape> = place
            .meshes
            .iter()
            .filter_map(|mesh| {
                origins
                    .iter()
                    .filter(|origin| origin.kind == RepairKind::Relay)
                    .filter(|origin| origin.meshes.contains(mesh))
                    .find_map(|origin| {
                        origin
                            .planned
                            .iter()
                            .find(|shape| shape.id.to_string() == *mesh)
                            .cloned()
                    })
            })
            .collect();
        if planned.len() == place.meshes.len() {
            origins.push(crate::paths::Origin {
                kind: RepairKind::World,
                key: place.key,
                planned,
                meshes: place.meshes,
                at: vec![place.at],
            });
        } else {
            refuse(refused, place.key, PathFixRefusal::RepairedOverHidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fingerprint_hash_is_the_same_from_one_version_to_the_next() {
        // FNV-1a of "a": a known value, so that a stored fingerprint stays
        // valid when Mod Mallet and Rust are updated.
        assert_eq!(fnv_str("a"), 0xe40c_292c);
        let mut hash = Fnv::new();
        hash.bytes(b"a");
        assert_eq!(hash.finish(), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn two_locations_in_one_cell_are_one_place() {
        let a = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 1,
            y: 2,
        };
        let b = PathLocation::Exterior {
            world: "tamriel".to_owned(),
            x: 1,
            y: 2,
        };
        assert!(same_place(&a, &b));
        assert!(!same_place(
            &a,
            &PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 2,
                y: 2
            }
        ));
    }
    fn mesh_with(class: Option<OverrideClass>) -> PathProvenance {
        PathProvenance {
            navmesh: "skyrim.esm:1000".to_owned(),
            winner: "mod.esp".to_owned(),
            base: None,
            class,
            change: mallet_core::paths_world::OverrideChange::default(),
            winner_serves: Vec::new(),
            losers: Vec::new(),
        }
    }

    #[test]
    fn an_override_that_is_not_preventive_is_told_as_refused() {
        for class in [OverrideClass::OwnPaths, OverrideClass::Mixed] {
            let graft = refused_override(&mesh_with(Some(class))).unwrap();
            assert_eq!(graft.class, class);
            assert_eq!(
                graft.fix,
                PathFix::Refused {
                    reason: PathFixRefusal::OverrideChangesPaths
                }
            );
            assert!(graft.removed.is_empty() && graft.added.is_empty());
        }
        // A preventive override is checked for a graft instead, and a mesh
        // with no override has nothing to tell.
        assert_eq!(
            refused_override(&mesh_with(Some(OverrideClass::Preventive))),
            None
        );
        assert_eq!(refused_override(&mesh_with(None)), None);
    }

    #[test]
    fn a_graft_refused_because_the_override_changed_the_paths_says_so() {
        assert_eq!(
            world_reason(PathFixRefusal::WinnerChanged),
            PathFixRefusal::OverrideChangesPaths
        );
        // The other reasons are told as they are.
        assert_eq!(
            world_reason(PathFixRefusal::SamePlace),
            PathFixRefusal::SamePlace
        );
        assert_eq!(
            in_the_world(PathFix::Refused {
                reason: PathFixRefusal::WinnerChanged
            }),
            PathFix::Refused {
                reason: PathFixRefusal::OverrideChangesPaths
            }
        );
        assert_eq!(
            in_the_world(PathFix::Refused {
                reason: PathFixRefusal::NoBase
            }),
            PathFix::Refused {
                reason: PathFixRefusal::NoBase
            }
        );
    }

    #[test]
    fn a_choice_with_a_region_asks_the_patch_to_lay_it_once() {
        let here = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: 5,
            y: 3,
        };
        let asking = WorldChoice {
            location: here.clone(),
            fingerprint: "f".to_owned(),
            steps: vec![
                WorldStep::Dissolve,
                WorldStep::Relay {
                    within: [1, 2, 3, 4],
                },
            ],
        };
        let mut repairs = PathRepairs {
            world: vec![asking.clone()],
            ..PathRepairs::default()
        };
        let builds = relay_builds(&repairs, &[]);
        let [build] = builds.as_slice() else {
            panic!("{builds:?}");
        };
        assert_eq!(build.key(), "relay|tamriel 5,3");
        assert_eq!(
            build.relay.as_ref().and_then(|relay| relay.within),
            Some([1, 2, 3, 4])
        );
        // A place that was refused lays nothing.
        let refused = [RefusedPath {
            navmesh: place_key(&here),
            reason: PathRefusal::Between {
                reason: PathFixRefusal::SetupChanged,
            },
        }];
        assert_eq!(relay_builds(&repairs, &refused), Vec::new());
        // A region the patch lays itself is not made twice.
        repairs.builds.push(builds[0].clone());
        assert_eq!(relay_builds(&repairs, &[]), Vec::new());
        // A choice without the step lays nothing.
        let plain = PathRepairs {
            world: vec![WorldChoice {
                steps: vec![WorldStep::Dissolve],
                ..asking
            }],
            ..PathRepairs::default()
        };
        assert_eq!(relay_builds(&plain, &[]), Vec::new());
    }
    #[test]
    fn the_triangles_left_alone_are_counted_by_reason() {
        use mallet_analysis::navmesh_audit::AnchorKind;
        let told = protected_by(&[
            (4, Reason::Linked),
            (1, Reason::Door),
            (2, Reason::Near(AnchorKind::Activator)),
            (3, Reason::Near(AnchorKind::Activator)),
            (5, Reason::Near(AnchorKind::NpcStart)),
        ]);
        let told: Vec<_> = told
            .into_iter()
            .map(|count| (count.reason, count.triangles))
            .collect();
        assert_eq!(
            told,
            vec![
                (ProtectedReason::Door, 1),
                (ProtectedReason::Link, 1),
                (ProtectedReason::Activator, 2),
                (ProtectedReason::NpcStart, 1),
            ]
        );
    }
}
