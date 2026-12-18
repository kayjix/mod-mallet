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
use mallet_game_bethesda::area::AreaObject;
use mallet_game_bethesda::navmesh_records::{NavmeshRecord, Repaired};
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::reader;
use crate::walkways::{ObjectShape, placed_object};

mod slits;

/// How far around the middle of the cell objects are read, in game units:
/// the cell and the eight around it.
const OBJECTS_RADIUS: f32 = 6144.0;

/// How far from a triangle that may be dissolved an object must stand for
/// its model to be read, in game units.
const OBJECTS_NEAR: f64 = 512.0;

/// The most objects whose models are read to tell what carries buried
/// triangles.
const MOST_OBJECTS: usize = 600;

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
    let game = options.game().ok()?;
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut around = Around::default();
    let (cell, objects) = match location {
        PathLocation::Exterior { world, x, y } => {
            let cells = around.worlds.entry(world.clone()).or_default();
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let centre = [
                (x.saturating_mul(4096).saturating_add(2048)) as f32,
                (y.saturating_mul(4096).saturating_add(2048)) as f32,
            ];
            let objects = reader.objects(world, centre, OBJECTS_RADIUS);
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

/// Which of the cell's meshes have triangles to dissolve, and what becomes
/// of the buried ones: by mesh, the counts and the triangles to dissolve.
fn buried_of(options: &ScanOptions, read: &Read) -> Vec<(BuriedCount, RecordId, Vec<u32>)> {
    let points = protection_points(&read.destinations);
    let used = read.used();
    let mut out = Vec::new();
    for id in read.cell_meshes() {
        let Some(index) = read
            .near
            .navmeshes
            .iter()
            .position(|shape| shape.used && shape.id == id)
        else {
            continue;
        };
        // What the game's paths hang on in the mesh's place: its own
        // places, and what is placed there that is no destination.
        let anchors = read
            .near
            .navmeshes
            .get(index)
            .map_or_default(|shape| anchors_of_placed(&read.anchors, &shape.place));
        let protection = Protection {
            points: &points,
            anchors: &anchors,
        };
        let mut found = paths_buried::buried(&read.near, index, &[], &protection);
        if found.buried > 0 {
            // Which of them an object carries is known only with the
            // models of the objects near them.
            found = with_objects(options, read, index, &found, &protection);
        }
        let (taken, needed) =
            paths_buried::dissolvable(&used, &id, &found.candidates, &read.destinations);
        let count = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        out.push((
            BuriedCount {
                navmesh: id.to_string(),
                triangles: count(found.triangles),
                buried: count(found.buried),
                carried: count(found.carried),
                protected: count(found.protected),
                protected_by: protected_by(&found.refused),
                needed: count(needed),
                dissolved: count(taken.len()),
                cut: cut_corners(read.near.navmeshes.get(index), &taken),
            },
            id,
            taken,
        ));
    }
    out
}

/// The buried triangles of the mesh at `index` with the models of the
/// objects near the first pass's candidates read.
fn with_objects(
    options: &ScanOptions,
    read: &Read,
    index: usize,
    first: &Buried,
    protection: &Protection<'_>,
) -> Buried {
    let Some(shape) = read.near.navmeshes.get(index) else {
        return first.clone();
    };
    let middles: Vec<[f64; 3]> = first
        .candidates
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
    let Some(shaped) = shaped_objects(options, read, &middles) else {
        return first.clone();
    };
    let hidden: Vec<Hidden<'_>> = shaped
        .placed
        .iter()
        .map(|(object, shape)| shape.hidden(object, &shaped.meshes))
        .collect();
    paths_buried::buried(&read.near, index, &hidden, protection)
}

/// Objects with their shapes, and the models read.
struct Shaped {
    placed: Vec<(PlacedObject, ObjectShape)>,
    meshes: BTreeMap<String, ModelMesh>,
}

/// The objects within [`OBJECTS_NEAR`] of any of `middles`, with their
/// shapes and models.
fn shaped_objects(options: &ScanOptions, read: &Read, middles: &[[f64; 3]]) -> Option<Shaped> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let mut placed = Vec::new();
    for object in &read.objects {
        if placed.len() >= MOST_OBJECTS {
            break;
        }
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
    let started = std::time::Instant::now();
    let read = read_place(options, location)?;
    let provenance = provenance_of(&read, stacks);
    let buried = buried_of(options, &read);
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
        choice,
    })
}

/// The records `choice` writes, each with the mesh as planned, to read back
/// and prove; or why none is written. The place is read again and refused
/// as changed where its fingerprint is not the one the choice carries.
pub(crate) fn world_records(
    options: &ScanOptions,
    choice: &WorldChoice,
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    let read = read_place(options, &choice.location).ok_or(PathFixRefusal::NotRead)?;
    if fingerprint(&read) != choice.fingerprint {
        return Err(PathFixRefusal::SetupChanged);
    }
    let mut records: Vec<(NavmeshRecord, NavmeshShape)> = Vec::new();
    let grafted: BTreeSet<String> = choice
        .steps
        .iter()
        .filter_map(|step| match step {
            WorldStep::Graft { navmesh, .. } => Some(navmesh.to_lowercase()),
            WorldStep::Dissolve | WorldStep::Slits { .. } => None,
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
                dissolved_by_mesh(&buried_of(options, &read))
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
                    add_record(&mut records, record, shape)?;
                }
            }
            WorldStep::Dissolve => {
                for (record, shape) in dissolve_records(options, &read, &grafted, &slit_meshes)? {
                    add_record(&mut records, record, shape)?;
                }
            }
            // Made after the loop, with what the other steps write.
            WorldStep::Slits { .. } => {}
        }
    }
    for (record, shape) in slit_records(options, &read, &grafted, &slit_meshes, &records)? {
        add_record(&mut records, record, shape)?;
    }
    if records.is_empty() {
        return Err(PathFixRefusal::NothingLost);
    }
    Ok(records)
}

/// Adds a record unless the choice writes that mesh already: a mesh is
/// written once.
fn add_record(
    records: &mut Vec<(NavmeshRecord, NavmeshShape)>,
    record: NavmeshRecord,
    shape: NavmeshShape,
) -> Result<(), PathFixRefusal> {
    if records
        .iter()
        .any(|(known, _)| known.navmesh == record.navmesh)
    {
        return Err(PathFixRefusal::NeighbourTaken);
    }
    records.push((record, shape));
    Ok(())
}

/// The records that dissolve the buried triangles of every mesh of the cell
/// that has some, except the meshes in `grafted` (a mesh is written once; it
/// is looked at again the next time). Refused where cutting would change
/// another mesh. The slits of `slit_meshes` are closed in the same mesh.
fn dissolve_records(
    options: &ScanOptions,
    read: &Read,
    grafted: &BTreeSet<String>,
    slit_meshes: &[slits::MeshSlits],
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    let used = read.used();
    // Counted before the reader is locked: counting takes the same lock, and
    // a mutex is not reentrant.
    let buried = buried_of(options, read);
    let reader = reader(options).ok_or(PathFixRefusal::NotRead)?;
    let reader = reader.lock().map_err(|_| PathFixRefusal::NotRead)?;
    let mut out = Vec::new();
    for (count, id, taken) in buried {
        if taken.is_empty() || grafted.contains(&count.navmesh.to_lowercase()) {
            continue;
        }
        let after = paths_buried::dissolved(&used, &id, &taken);
        // Nothing but this mesh changes: what hangs on other meshes is
        // protected, so a neighbour that changes is a surprise.
        let changed = after
            .iter()
            .filter(|shape| shape.id != id)
            .filter(|shape| {
                used.iter()
                    .find(|before| before.id == shape.id)
                    .is_none_or(|before| before.edges != shape.edges)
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
        out.push((record, planned));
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
    written: &[(NavmeshRecord, NavmeshShape)],
) -> Result<Vec<(NavmeshRecord, NavmeshShape)>, PathFixRefusal> {
    let todo: Vec<&slits::MeshSlits> = slit_meshes
        .iter()
        .filter(|mesh| {
            !mesh.found.closed.is_empty()
                && !grafted.contains(&mesh.id.to_string().to_lowercase())
                && !written
                    .iter()
                    .any(|(record, _)| record.navmesh.to_string() == mesh.id.to_string())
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

/// Adds the records of the places of `repairs` the user chose to `records`,
/// each place's meshes and the repair's key in `origins` for the read-back
/// proof; a place whose records are not written is named in `refused` by its
/// key, with the reason. A mesh another repair of the patch writes refuses
/// the place whole; this runs before the paths to build, which check their
/// own meshes against the records of this choice, so the order is safe both
/// ways.
pub(crate) fn add_world_records(
    options: &ScanOptions,
    repairs: &PathRepairs,
    records: &mut BTreeMap<String, NavmeshRecord>,
    refused: &mut Vec<RefusedPath>,
    origins: &mut Vec<crate::paths::Origin>,
) {
    for choice in &repairs.world {
        let key = place_key(&choice.location);
        let outcome = world_records(options, choice).and_then(|found| {
            let taken = found
                .iter()
                .any(|(record, _)| records.contains_key(&record.navmesh.to_string()));
            if taken {
                Err(PathFixRefusal::RepairedOverHidden)
            } else {
                Ok(found)
            }
        });
        match outcome {
            Ok(found) => {
                let (place, centre) = choice.location.place_and_centre();
                let meshes: Vec<String> = found
                    .iter()
                    .map(|(record, _)| record.navmesh.to_string())
                    .collect();
                origins.push(crate::paths::Origin {
                    kind: RepairKind::World,
                    key,
                    planned: found.iter().map(|(_, shape)| shape.clone()).collect(),
                    meshes,
                    at: vec![(
                        place.to_owned(),
                        centre.map(|[x, y]| {
                            #[allow(clippy::cast_precision_loss)]
                            [x as f32, y as f32]
                        }),
                    )],
                });
                for (record, _) in found {
                    records.insert(record.navmesh.to_string(), record);
                }
            }
            Err(reason) => {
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
