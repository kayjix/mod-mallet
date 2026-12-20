//! The paths characters walk on that run over hidden objects (ADR 0051):
//! for the scan, those of the patch in the game; for the window, those of
//! objects the user is about to hide, and what taking those paths out
//! would leave (ADR 0052). Only reads.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use mallet_analysis::navmesh_repair::{self, PathsRepair};
use mallet_analysis::path_repair;
use mallet_analysis::walkways::{self, Carried, Hidden};
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::{BaseKind, Bounds, Place, PlacedObject};
use mallet_core::grid::whole;
use mallet_core::mesh::{CutOffPath, HiddenWalkways, PathRepair, Walkway};
use mallet_core::walkway_repair::{DoorRelink, RepairedPaths, WalkwayRepair};
use mallet_core::{Facts, InstalledPatch, ObjectRef};
use mallet_game_bethesda::area::{AreaObject, AreaReader};
pub use mallet_game_bethesda::navmesh_records::NavmeshRecord;
use mallet_game_bethesda::navmesh_records::Repaired;
use mallet_game_bethesda::walkways::Around;

use crate::ScanOptions;
use crate::area::{library, reader};

/// How far around the point the objects asked about are looked for, in
/// game units: the cell they are in and its neighbours.
pub(crate) const SEARCH_RADIUS: f32 = 4096.0;

/// The objects the patch in the game hides, by the identity the plugins
/// use.
pub(crate) fn hidden_by(patch: Option<&InstalledPatch>) -> Vec<RecordId> {
    patch
        .iter()
        .flat_map(|patch| &patch.objects)
        .map(record_id)
        .collect()
}

/// The cells around the objects that the patch in the game hides, as far
/// as `facts` know them, whose navigation meshes, ground and the places
/// characters walk to are to be read (ADR 0059): their models are added to
/// `models`, to be read with the other models. `None` where there are none.
pub(crate) fn near_hidden_places(facts: &Facts, models: &mut BTreeSet<String>) -> Option<Around> {
    let needs = walkways::hidden_needs(facts);
    for object in &needs.cut_short {
        tracing::warn!(
            object = %object,
            cells_each_way = walkways::MOST_CELLS_AWAY,
            "hidden object reaches further than the cells read for it: the paths over the rest of it are not looked at"
        );
    }
    models.extend(needs.models);
    let names: BTreeMap<&RecordId, &str> = facts
        .objects
        .place_names
        .iter()
        .map(|place| (&place.id, place.editor_id.as_str()))
        .collect();
    let mut around = Around {
        interiors: needs.interiors,
        ..Around::default()
    };
    for (world, cells) in needs.worlds {
        if let Some(name) = names.get(&world) {
            around
                .worlds
                .entry((*name).to_owned())
                .or_default()
                .extend(cells);
        }
    }
    (!around.is_empty()).then_some(around)
}

/// Says what was read for [`near_hidden_places`].
pub(crate) fn near_hidden_read(
    facts: &Facts,
    near: &NearHidden,
    destinations: &[PlacedDestination],
    elapsed: std::time::Duration,
) {
    tracing::info!(
        hidden = facts.hidden_objects.len(),
        navmeshes = near.navmeshes.len(),
        destinations = destinations.len(),
        elapsed_ms = elapsed.as_millis(),
        "read the paths around the objects the patch hides"
    );
}

/// The paths characters walk on that run over `objects`, which stand in
/// the worldspace `place` near `centre`, or, without a centre, in the
/// interior cell `place` (by its editor ID). Every plugin's version of
/// each path is given, with whether the game uses it. `None` if the setup
/// cannot be read.
pub fn hidden_walkways(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    objects: &[ObjectRef],
) -> Option<HiddenWalkways> {
    let started = std::time::Instant::now();
    let gathered = gather(options, place, centre, objects, false)?;
    let Gathered { placed, near, .. } = &gathered;
    let hidden = gathered.hidden();
    let carried = walkways::carried(&hidden, near);
    let repair = path_repair(near, &carried);
    let found_paths = carried.len();
    let walkways: Vec<Walkway> = carried
        .into_iter()
        .filter_map(|carried| {
            let object = hidden.get(carried.hidden)?.object;
            let shape = near.navmeshes.get(carried.navmesh)?;
            // The object as the window named it.
            let asked = objects.iter().find(|asked| record_id(asked) == object.id)?;
            Some(Walkway {
                object: asked.clone(),
                navmesh: shape.id.to_string(),
                plugin: shape.plugin.clone(),
                used: shape.used,
                cell: shape.place_name.clone(),
                triangles: u32::try_from(carried.triangles.len()).unwrap_or(u32::MAX),
            })
        })
        .collect();
    let not_told = not_told(found_paths, walkways.len());
    if not_told > 0 {
        tracing::warn!(
            place,
            not_told,
            "paths over objects to hide could not be told: their object or mesh was not matched"
        );
    }
    let cut_short: Vec<ObjectRef> = objects
        .iter()
        .filter(|asked| gathered.cut_short.contains(&record_id(asked)))
        .cloned()
        .collect();
    tracing::info!(
        place,
        objects = objects.len(),
        found = hidden.len(),
        walkways = walkways.len(),
        repair_safe = repair.safe,
        elapsed_ms = started.elapsed().as_millis(),
        "looked for paths over objects to hide"
    );
    Some(HiddenWalkways {
        place: place.to_owned(),
        found: objects
            .iter()
            .filter(|asked| placed.iter().any(|known| known.id == record_id(asked)))
            .cloned()
            .collect(),
        walkways,
        repair,
        not_told,
        cut_short,
    })
}

/// How many of the `found` paths over hidden objects are not among the
/// `told` ones.
fn not_told(found: usize, told: usize) -> u32 {
    u32::try_from(found.saturating_sub(told)).unwrap_or(u32::MAX)
}

/// The objects asked about as the analyses know them, their models, and
/// the navigation meshes and ground of their cells.
struct Gathered {
    placed: Vec<PlacedObject>,
    shapes: Vec<ObjectShape>,
    meshes: BTreeMap<String, ModelMesh>,
    near: NearHidden,
    /// By mesh of `near`, the triangles the plugins flag as water.
    swimming: mallet_game_bethesda::walkways::Swimming,
    around: Around,
    /// The objects that reach further than the cells read for them.
    cut_short: Vec<RecordId>,
}

impl Gathered {
    fn hidden(&self) -> Vec<Hidden<'_>> {
        self.placed
            .iter()
            .zip(&self.shapes)
            .map(|(object, shape)| shape.hidden(object, &self.meshes))
            .collect()
    }
}

/// Reads `objects`, which stand in the worldspace `place` near `centre`,
/// or, without a centre, in the interior cell `place`, with the
/// navigation meshes and the ground of the cells they reach into; with
/// `wider`, also of the cells around those outside, whose meshes may lead
/// onto theirs.
fn gather(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    objects: &[ObjectRef],
    wider: bool,
) -> Option<Gathered> {
    let wanted: HashSet<RecordId> = objects.iter().map(record_id).collect();
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let (placed, cell) = if let Some(centre) = centre {
        (reader.objects(place, centre, SEARCH_RADIUS), None)
    } else {
        let cell = reader.interior_cell(place)?;
        (reader.interior(place), Some(cell))
    };
    let found: Vec<AreaObject> = placed
        .into_iter()
        .filter(|object| wanted.contains(&object.id))
        .collect();

    // Their models, from the files the game uses.
    let library = library(options)?;
    let (shapes, meshes) = models_of(&mut reader, &library, &found);

    let placed: Vec<PlacedObject> = found
        .iter()
        .filter_map(|object| placed_object(object, cell.as_ref()))
        .collect();
    let mut gathered = Gathered {
        placed,
        shapes,
        meshes,
        near: NearHidden::default(),
        swimming: Vec::new(),
        around: Around::default(),
        cut_short: Vec::new(),
    };
    let mut around = Around::default();
    if let Some(cell) = &cell {
        around.interiors.insert(cell.clone());
    } else {
        let cells = around.worlds.entry(place.to_owned()).or_default();
        let mut cut_short = Vec::new();
        for object in &gathered.hidden() {
            let reached = walkways::cells_reached(object);
            cells.extend(reached.cells);
            if reached.cut {
                tracing::warn!(
                    object = %object.object.id,
                    cells_each_way = walkways::MOST_CELLS_AWAY,
                    "object to hide reaches further than the cells read for it: the paths over the rest of it are not looked at"
                );
                cut_short.push(object.object.id.clone());
            }
        }
        gathered.cut_short = cut_short;
        if wider {
            let reached: Vec<(i32, i32)> = cells.iter().copied().collect();
            for (x, y) in reached {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        cells.insert((x + dx, y + dy));
                    }
                }
            }
        }
    }
    if !gathered.placed.is_empty() {
        // A repair starts from the meshes without its own earlier copy.
        if wider {
            let (near, _, swimming) = reader.navmeshes_to_repair_swimming(&around);
            gathered.near = near;
            gathered.swimming = swimming;
        } else {
            gathered.near = reader.navmeshes(&around);
        }
    }
    gathered.around = around;
    Some(gathered)
}

/// What is known of a placed object's shape before its model is read: the
/// model, and the box that stands for it where the model cannot be read
/// (only for the kinds whose box is solid,
/// [`mallet_core::facts::objects::BaseKind::box_is_solid`]). Every command
/// about paths over hidden objects takes its objects' shapes from here, so
/// that they follow the same rule as the scan's check.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ObjectShape {
    /// The model, below the data directory.
    pub(crate) model: Option<String>,
    /// The box its record gives, for the kinds whose box is solid.
    pub(crate) bounds: Option<Bounds>,
    /// Whether it is an item, a light or a plant: no path is laid around it.
    pub(crate) passable: bool,
    /// What kind of object its base is, where known.
    pub(crate) kind: Option<BaseKind>,
}

impl ObjectShape {
    /// Whether nothing is known of what the object looks like: neither a
    /// model nor a box, as for a marker, or for an object whose base was
    /// not found.
    pub(crate) fn is_shapeless(&self) -> bool {
        self.model.is_none() && self.bounds.is_none()
    }

    /// The one rule for an object without a shape where paths are built
    /// or laid anew (ADR 0118): one that was asked for (`wanted`) could
    /// not be given ground to stand on, so the work is refused as not
    /// read; any other takes no place and is left out, which `Ok` says.
    ///
    /// # Errors
    ///
    /// [`PathBuildRefusal::NotRead`] for a wanted object.
    pub(crate) fn without_shape(
        wanted: bool,
    ) -> Result<(), mallet_core::path_build::PathBuildRefusal> {
        if wanted {
            return Err(mallet_core::path_build::PathBuildRefusal::NotRead);
        }
        Ok(())
    }

    /// The shape of what `object` places, as the setup `reader` reads knows
    /// it.
    pub(crate) fn of(reader: &mut AreaReader, object: &AreaObject) -> Self {
        reader.base(&object.base).map_or_default(|base| Self {
            model: (!base.model.is_empty()).then(|| base.model.clone()),
            bounds: base.bounds,
            passable: base.passable,
            kind: base.kind,
        })
    }

    /// `object` with this shape, its model taken from `meshes` where it was
    /// read.
    pub(crate) fn hidden<'a>(
        &'a self,
        object: &'a PlacedObject,
        meshes: &'a BTreeMap<String, ModelMesh>,
    ) -> Hidden<'a> {
        Hidden {
            object,
            mesh: self.model.as_ref().and_then(|model| meshes.get(model)),
            bounds: self.bounds.as_ref(),
            kind: self.kind,
        }
    }
}

/// The models of `objects`, from the files the game uses: each object's
/// shape, and the surface of every model that could be read.
pub(crate) fn models_of(
    reader: &mut AreaReader,
    library: &mallet_game_bethesda::lod_library::LodLibrary,
    objects: &[AreaObject],
) -> (Vec<ObjectShape>, BTreeMap<String, ModelMesh>) {
    let shapes: Vec<ObjectShape> = objects
        .iter()
        .map(|object| ObjectShape::of(reader, object))
        .collect();
    let meshes = meshes_of_models(library, &shapes);
    (shapes, meshes)
}

/// The surfaces of the models of `shapes` that could be read from the files
/// the game uses, by model.
pub(crate) fn meshes_of_models<'a>(
    library: &mallet_game_bethesda::lod_library::LodLibrary,
    shapes: impl IntoIterator<Item = &'a ObjectShape>,
) -> BTreeMap<String, ModelMesh> {
    let mut meshes: BTreeMap<String, ModelMesh> = BTreeMap::new();
    for model in shapes.into_iter().filter_map(|shape| shape.model.as_ref()) {
        if !meshes.contains_key(model)
            && let Some(mesh) = library
                .read(model)
                .and_then(|bytes| mallet_game_bethesda::models::model_mesh(&bytes))
        {
            meshes.insert(model.clone(), mesh);
        }
    }
    meshes
}

/// What repairing the paths over `objects` does (ADR 0058), for the
/// window to show: the triangles taken out and those laid instead, by
/// navigation mesh. `objects` stand in `place` as for [`hidden_walkways`].
/// `None` if the setup cannot be read.
pub fn walkway_repair(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    objects: &[ObjectRef],
) -> Option<WalkwayRepair> {
    let started = std::time::Instant::now();
    let (gathered, repair, records, _) = repaired(options, place, centre, objects, None, &[])?;
    let corners = |shape: &mallet_core::facts::navmeshes::NavmeshShape, triangle: u32| {
        let corners = shape.triangles.get(usize::try_from(triangle).ok()?)?;
        let at = |vertex: u32| shape.vertices.get(usize::try_from(vertex).ok()?).copied();
        Some([at(corners[0])?, at(corners[1])?, at(corners[2])?])
    };
    let navmeshes: Vec<RepairedPaths> = repair
        .navmeshes
        .iter()
        .filter(|mesh| !mesh.removed.is_empty() || !mesh.added.is_empty())
        .filter_map(|mesh| {
            let before = gathered.near.navmeshes.get(mesh.navmesh)?;
            Some(RepairedPaths {
                navmesh: before.id.to_string(),
                plugin: before.plugin.clone(),
                cell: before.place_name.clone(),
                removed: mesh
                    .removed
                    .iter()
                    .filter_map(|triangle| corners(before, *triangle))
                    .collect(),
                added: mesh
                    .added
                    .iter()
                    .filter_map(|triangle| corners(&mesh.after, *triangle))
                    .collect(),
                moved: Vec::new(),
                water: u32::try_from(mesh.water.len()).unwrap_or(u32::MAX),
                writable: records.iter().any(|record| record.navmesh == before.id),
            })
        })
        .collect();
    let laid = repair.laid.len();
    let bare = repair.bare;
    tracing::info!(
        place,
        objects = objects.len(),
        removed = repair.removed(),
        added = repair.added(),
        areas_laid = laid,
        bare_objects = bare,
        records = records.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "worked out how to repair the paths over objects to hide"
    );
    Some(WalkwayRepair {
        place: place.to_owned(),
        navmeshes,
        areas_laid: u32::try_from(laid).unwrap_or(u32::MAX),
        bare_objects: u32::try_from(bare).unwrap_or(u32::MAX),
        lost_doors: repair.lost_doors.iter().map(ToString::to_string).collect(),
    })
}

/// The navigation mesh records to override so that the paths over
/// `objects` are repaired (ADR 0058), for the patch writer: one per mesh
/// the repair changes, a copy of the version the game uses with its
/// geometry repaired. `objects` are all the objects the patch hides in
/// `place`, as for [`hidden_walkways`]; `navmeshes`, if given, keeps only
/// the repairs of the meshes the user chose, named as in
/// [`RepairedPaths::navmesh`]. The door triangles of `relinks` are
/// re-attached to their kept doors in the same copies, a mesh that needs
/// nothing else copied for them alone (ADR 0088). Also returns the
/// re-attachments that could not be made. `None` if the setup cannot be
/// read.
pub fn repaired_navmeshes(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    objects: &[ObjectRef],
    navmeshes: Option<&BTreeSet<String>>,
    relinks: &[DoorRelink],
) -> Option<(Vec<NavmeshRecord>, Vec<DoorRelink>)> {
    let (_, _, records, missed) = repaired(options, place, centre, objects, navmeshes, relinks)?;
    Some((records, missed))
}

/// The versions the game uses of the meshes in `near` with the paths over
/// `hidden` repaired (ADR 0058), for following where characters go (ADR
/// 0059). Triangles taken out stay, leading nowhere. The same repair as the
/// one written ([`navmesh_repair::repair_swimming`]), which differs from it
/// only by the water flags of new triangles, and a shape carries none.
pub(crate) fn repaired_shapes(
    near: &NearHidden,
    hidden: &[Hidden<'_>],
    carried: &[Carried],
) -> Vec<NavmeshShape> {
    let repair = navmesh_repair::repair(near, hidden, carried);
    let mut changed: BTreeMap<usize, NavmeshShape> = repair
        .navmeshes
        .into_iter()
        .map(|mesh| (mesh.navmesh, mesh.after))
        .collect();
    near.navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| changed.remove(&index).unwrap_or_else(|| shape.clone()))
        .collect()
}

/// The repair of the paths over `objects`, the records it writes, and the
/// re-attachments of `relinks` that could not be made. With `chosen`, only
/// the meshes named there are repaired; a mesh with door triangles to
/// re-attach is copied for them all the same, unrepaired.
fn repaired(
    options: &ScanOptions,
    place: &str,
    centre: Option<[f32; 2]>,
    objects: &[ObjectRef],
    chosen: Option<&BTreeSet<String>>,
    relinks: &[DoorRelink],
) -> Option<(Gathered, PathsRepair, Vec<NavmeshRecord>, Vec<DoorRelink>)> {
    // The hidden doors are read with the other objects, so that the meshes
    // around them are read as well.
    let mut asked: Vec<ObjectRef> = objects.to_vec();
    for relink in relinks {
        if !asked.contains(&relink.from) {
            asked.push(relink.from.clone());
        }
    }
    let gathered = gather(options, place, centre, &asked, true)?;
    let hidden = gathered.hidden();
    let carried = walkways::carried(&hidden, &gathered.near);
    let repair =
        navmesh_repair::repair_swimming(&gathered.near, &hidden, &carried, &gathered.swimming);
    let empty = BTreeSet::new();
    let wanted = |index: usize| {
        chosen.is_none_or(|chosen| {
            gathered
                .near
                .navmeshes
                .get(index)
                .is_some_and(|shape| chosen.contains(&shape.id.to_string()))
        })
    };
    // Each mesh that changes, by its place among those read: after the
    // repair, with the triangles taken out and those in water.
    let mut changed: BTreeMap<usize, (NavmeshShape, &BTreeSet<u32>, &BTreeSet<u32>)> = repair
        .navmeshes
        .iter()
        .filter(|mesh| wanted(mesh.navmesh))
        .map(|mesh| {
            (
                mesh.navmesh,
                (mesh.after.clone(), &mesh.removed, &mesh.water),
            )
        })
        .collect();
    let (made, mut missed) = relink(&gathered.near.navmeshes, &mut changed, relinks, &empty);
    let repaired: Vec<Repaired<'_>> = changed
        .iter()
        .filter_map(|(index, (after, removed, water))| {
            Some(Repaired {
                before: gathered.near.navmeshes.get(*index)?,
                after,
                removed,
                water,
            })
        })
        .collect();
    let records = if repaired.is_empty() {
        Vec::new()
    } else {
        let reader = reader(options)?;
        let reader = reader.lock().ok()?;
        reader.navmesh_records(&gathered.around, &repaired)
    };
    // A re-attachment whose mesh could not be copied is not made.
    for relink in made {
        if !records.iter().any(|record| makes(record, relink)) {
            missed.push(relink.clone());
        }
    }
    drop(repaired);
    drop(hidden);
    Some((gathered, repair, records, missed))
}

/// Whether the copy `record` makes the re-attachment `relink` (ADR 0088):
/// it is a copy of its mesh, and the door entry it renames is there.
pub(crate) fn makes(record: &NavmeshRecord, relink: &DoorRelink) -> bool {
    record.navmesh == record_id(&relink.navmesh)
        && record.relinks_made().iter().any(|done| {
            u32::from(done.triangle) == relink.triangle && done.from == record_id(&relink.from)
        })
}

/// A mesh as it changes: after the repair, with the triangles taken out
/// and those in water.
type Changed<'a> = (NavmeshShape, &'a BTreeSet<u32>, &'a BTreeSet<u32>);

/// Re-attaches the door triangles of `relinks` in the meshes that change,
/// by their place among `navmeshes`; a mesh that does not change yet is
/// added unrepaired. Returns the re-attachments made, and those that could
/// not be: the mesh or the entry is not there, or the triangle is taken
/// out.
fn relink<'a, 'r>(
    navmeshes: &[NavmeshShape],
    changed: &mut BTreeMap<usize, Changed<'a>>,
    relinks: &'r [DoorRelink],
    empty: &'a BTreeSet<u32>,
) -> (Vec<&'r DoorRelink>, Vec<DoorRelink>) {
    let mut missed: Vec<DoorRelink> = Vec::new();
    let mut made: Vec<&'r DoorRelink> = Vec::new();
    for relink in relinks {
        let (navmesh, from, to) = (
            record_id(&relink.navmesh),
            record_id(&relink.from),
            record_id(&relink.to),
        );
        let found = navmeshes
            .iter()
            .position(|shape| shape.used && shape.id == navmesh);
        let Some((index, shape)) = found.and_then(|index| Some((index, navmeshes.get(index)?)))
        else {
            missed.push(relink.clone());
            continue;
        };
        let (after, removed, _) = changed
            .entry(index)
            .or_insert_with(|| (shape.clone(), empty, empty));
        let mut hit = false;
        if !removed.contains(&relink.triangle) {
            for (triangle, door) in &mut after.doors {
                if *triangle == relink.triangle && *door == from {
                    door.clone_from(&to);
                    hit = true;
                }
            }
        }
        if hit {
            made.push(relink);
        } else {
            missed.push(relink.clone());
        }
    }
    (made, missed)
}

/// Square game units per square metre: a metre is about 70 units.
const UNITS_PER_SQUARE_METRE: f64 = 70.0 * 70.0;

/// What taking the triangles in `carried` out of the paths in `near`
/// would leave, for the window.
fn path_repair(near: &NearHidden, carried: &[Carried]) -> PathRepair {
    let repair = path_repair::repair(near, carried);
    let triangles: usize = repair.cuts.values().map(BTreeSet::len).sum();
    PathRepair {
        triangles: u32::try_from(triangles).unwrap_or(u32::MAX),
        safe: repair.is_safe(),
        cut_off: repair
            .cut_off
            .iter()
            .map(|part| CutOffPath {
                cell: part
                    .navmeshes
                    .iter()
                    .find_map(|index| near.navmeshes.get(*index)?.place_name.clone()),
                centre: part.centre.map(whole),
                square_metres: square_metres(part.area),
                doors: part.doors.iter().map(ToString::to_string).collect(),
            })
            .collect(),
        lost_doors: repair.lost_doors.iter().map(ToString::to_string).collect(),
    }
}

/// An area in square game units, in whole square metres.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn square_metres(area: f64) -> u32 {
    // Clamped before converting.
    (area / UNITS_PER_SQUARE_METRE)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32
}

/// An object as the window names it, by the identity the plugins use.
pub(crate) fn record_id(object: &ObjectRef) -> RecordId {
    RecordId {
        plugin: object.plugin.to_lowercase(),
        local_id: object.local_id,
    }
}

/// An object read up close as the analyses know placed objects.
pub(crate) fn placed_object(object: &AreaObject, cell: Option<&RecordId>) -> Option<PlacedObject> {
    let place = match (&object.world, cell) {
        (Some(world), _) => Place::Exterior {
            worldspace: world.clone(),
        },
        (None, Some(cell)) => Place::Interior { cell: cell.clone() },
        (None, None) => return None,
    };
    Some(PlacedObject {
        id: object.id.clone(),
        plugin: object.plugin.clone(),
        base: object.base.clone(),
        place,
        position: object.position.map(whole),
        rotation: object.rotation.map(|angle| whole(angle * 1000.0)),
        scale: whole(object.scale * 1000.0),
        persistent: false,
        large: false,
        moved: None,
    })
}
