//! The reader of the real setup (ADR 0124): one serial read of the plugins
//! for the whole scope, cut into cells, and the model surfaces from the
//! game's files. Only reads.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape, NearHidden};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_game_bethesda::Game;
use mallet_game_bethesda::area::{AreaObject, AreaReader, CellLand};
use mallet_game_bethesda::ingest::VirtualData;
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::walkways::Around;

use super::hash::{Hash128, Hasher128};
use super::models::ModelSource;
use super::snapshot::{
    Cell, CellData, OfficialCell, OfficialLand, PlaceData, PlaceKey, WorldObject, WorldSnapshot,
};
use super::source::{CellChoice, WorldReader, WorldScope};
use crate::ScanOptions;

/// How far from the origin, in cells, a worldspace is searched when the
/// scope is "every cell with a navigation mesh" and no cells are named.
const SEARCH_RADIUS: i32 = 100;

/// The side of a cell in game units.
const CELL: f64 = 4096.0;

/// Reads the setup `options` describe.
pub struct SetupReader {
    game: Game,
    reader: AreaReader,
    /// The same setup with the official plugins alone: what the game has
    /// without any mod.
    official: AreaReader,
    plugins: Vec<(String, PathBuf)>,
}

impl SetupReader {
    /// A reader of the setup, or `None` if the game or its folder is not
    /// known.
    #[must_use]
    pub fn new(options: &ScanOptions) -> Option<Self> {
        let (game, game_dir) = options.known_game()?;
        let plugins = mallet_game_bethesda::ingest::active_plugin_files_in(
            game,
            &game_dir,
            options.local_dir.as_deref(),
            &VirtualData::default(),
        );
        let reader = AreaReader::open(game, &game_dir, options.local_dir.as_deref());
        let official = reader.official_only();
        Some(Self {
            game,
            reader,
            official,
            plugins,
        })
    }

    /// The reader of the setup and the source of its model surfaces, for a
    /// run. `None` if the setup is not known.
    #[must_use]
    pub fn for_options(options: &ScanOptions) -> Option<(Self, Arc<dyn ModelSource>)> {
        let reader = Self::new(options)?;
        let library = crate::area::library(options)?;
        Some((reader, Arc::new(LibraryModels { library })))
    }
}

/// Model surfaces read from the game's files.
pub struct LibraryModels {
    library: Arc<LodLibrary>,
}

impl ModelSource for LibraryModels {
    fn read(&self, path: &str) -> Option<Arc<ModelMesh>> {
        self.library
            .read(path)
            .and_then(|bytes| mallet_game_bethesda::models::model_mesh(&bytes))
            .map(Arc::new)
    }
}

/// The cell a point of a worldspace lies in.
fn cell_of_point(x: f64, y: f64) -> Cell {
    // Positions are within a few hundred cells of the origin.
    #[allow(clippy::cast_possible_truncation)]
    ((x / CELL).floor() as i32, (y / CELL).floor() as i32)
}

fn placed_object(object: &AreaObject, cell: Option<&RecordId>) -> Option<PlacedObject> {
    let place = match (&object.world, cell) {
        (Some(world), _) => Place::Exterior {
            worldspace: world.clone(),
        },
        (None, Some(cell)) => Place::Interior { cell: cell.clone() },
        (None, None) => return None,
    };
    // Whole game units and thousandths, as everywhere else.
    #[allow(clippy::cast_possible_truncation)]
    let whole = |value: f32| value.round() as i32;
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

/// What the game alone (the official plugins) has in the cells of one
/// read, taken in one batch beside the setup's own read.
#[derive(Default)]
struct OfficialRead {
    /// The versions of the navigation meshes the game alone uses, by cell.
    navmeshes: Vec<(Cell, mallet_core::facts::navmeshes::NavmeshShape)>,
    /// The game alone's land, of every worldspace that has it.
    ground: Vec<GroundCell>,
}

/// Whether two placed objects are the same thing in the same place: what
/// tells a mod's change from the game's own version.
fn same_object(a: &WorldObject, b: &WorldObject) -> bool {
    a.object.id == b.object.id
        && a.object.base == b.object.base
        && a.object.position == b.object.position
        && a.object.rotation == b.object.rotation
        && a.object.scale == b.object.scale
        && a.model == b.model
        && a.passable == b.passable
}

/// An object as the detection needs it, with what its base says.
fn world_object(
    reader: &mut AreaReader,
    object: &AreaObject,
    cell: Option<&RecordId>,
) -> Option<WorldObject> {
    let base = reader.base(&object.base).cloned()?;
    let placed = placed_object(object, cell)?;
    Some(WorldObject {
        object: placed,
        model: (!base.passable && !base.model.is_empty()).then(|| base.model.clone()),
        bounds: base.bounds,
        kind: base.kind,
        passable: base.passable,
    })
}

/// Sets what the game alone has on every cell of `data` that is `wanted`:
/// its versions of the meshes, its land and the difference of its objects to
/// the setup's. `objects` are the game's objects, by cell. A cell that only
/// the game has objects in is added.
fn attach_official(
    data: &mut BTreeMap<Cell, CellData>,
    read: OfficialRead,
    objects: &BTreeMap<Cell, Vec<WorldObject>>,
    wanted: &BTreeSet<Cell>,
) {
    let OfficialRead { navmeshes, ground } = read;
    let mut ground: BTreeMap<Cell, GroundCell> = ground
        .into_iter()
        .map(|cell| ((cell.x, cell.y), cell))
        .collect();
    let mut meshes: BTreeMap<Cell, Vec<usize>> = BTreeMap::new();
    for (cell, shape) in &navmeshes {
        let Some(slot) = data.get(cell).and_then(|cell_data| {
            cell_data.navmeshes.iter().position(|mine| {
                mine.id == shape.id && mine.plugin.eq_ignore_ascii_case(&shape.plugin)
            })
        }) else {
            continue;
        };
        meshes.entry(*cell).or_default().push(slot);
    }
    for cell in wanted {
        let own = data.entry(*cell).or_default();
        let mut game = objects.get(cell).cloned().unwrap_or_default();
        game.sort_by(|a, b| a.object.id.cmp(&b.object.id));
        let mine: HashMap<&RecordId, &WorldObject> = own
            .objects
            .iter()
            .map(|object| (&object.object.id, object))
            .collect();
        let theirs: HashMap<&RecordId, &WorldObject> = game
            .iter()
            .map(|object| (&object.object.id, object))
            .collect();
        let removed: Vec<RecordId> = own
            .objects
            .iter()
            .filter(|object| {
                !theirs
                    .get(&object.object.id)
                    .is_some_and(|other| same_object(object, other))
            })
            .map(|object| object.object.id.clone())
            .collect();
        let added: Vec<WorldObject> = game
            .iter()
            .filter(|object| {
                !mine
                    .get(&object.object.id)
                    .is_some_and(|other| same_object(other, object))
            })
            .cloned()
            .collect();
        let official_ground = ground.remove(cell);
        let land = if official_ground == own.ground {
            OfficialLand::Same
        } else {
            OfficialLand::Differs(official_ground)
        };
        let mut slots = meshes.remove(cell).unwrap_or_default();
        slots.sort_unstable();
        own.official = Some(OfficialCell {
            meshes: slots,
            land,
            removed,
            added,
        });
    }
}

/// The worldspace a place called `world` is: the one the meshes named after
/// it lie in, else the one most of `meshes` lie in.
fn world_id_of<'a>(
    meshes: impl Iterator<Item = &'a NavmeshShape> + Clone,
    world: &str,
) -> Option<RecordId> {
    meshes
        .clone()
        .find_map(|shape| {
            let Place::Exterior { worldspace } = &shape.place else {
                return None;
            };
            let name = shape.place_name.as_deref()?;
            let (named, _) = name.rsplit_once(' ')?;
            named
                .eq_ignore_ascii_case(world)
                .then(|| worldspace.clone())
        })
        .or_else(|| main_worldspace(meshes))
}

/// The worldspace most of `meshes` lie in.
fn main_worldspace<'a>(meshes: impl Iterator<Item = &'a NavmeshShape>) -> Option<RecordId> {
    let mut counts: BTreeMap<&RecordId, usize> = BTreeMap::new();
    for shape in meshes {
        if let Place::Exterior { worldspace } = &shape.place {
            *counts.entry(worldspace).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(id, _)| id.clone())
}

fn land_hash(land: &CellLand) -> Hash128 {
    let mut hasher = Hasher128::new();
    hasher.int(i64::from(land.x)).int(i64::from(land.y));
    hasher.number(land.heights.len() as u64);
    for height in &land.heights {
        hasher.number(u64::from(height.to_bits()));
    }
    hasher.number(u64::from(land.water.map_or(0, f32::to_bits)));
    hasher.finish()
}

/// What the game alone has in the cells `around`: one more batch read, of
/// the official plugins only.
fn read_official(reader: &AreaReader, around: &Around) -> OfficialRead {
    let (near, _) = reader.navmeshes_with_destinations(around);
    let mut read = OfficialRead::default();
    for shape in near.navmeshes.into_iter().filter(|shape| shape.used) {
        let Some(vertex) = shape.vertices.first() else {
            continue;
        };
        let cell = cell_of_point(f64::from(vertex[0]), f64::from(vertex[1]));
        read.navmeshes.push((cell, shape));
    }
    read.ground = near.ground;
    read
}

/// Everything the game alone has in the cells of a worldspace `around`
/// and the rectangle `centre`, `radius`: meshes, land and objects by cell.
/// It runs beside the read of the setup, on its own reader.
fn read_game_alone(
    reader: &mut AreaReader,
    world: &str,
    around: &Around,
    centre: [f32; 2],
    radius: f32,
) -> (OfficialRead, BTreeMap<Cell, Vec<WorldObject>>) {
    let read = read_official(reader, around);
    let mut objects: BTreeMap<Cell, Vec<WorldObject>> = BTreeMap::new();
    for object in reader.objects(world, centre, radius) {
        let cell = cell_of_point(f64::from(object.position[0]), f64::from(object.position[1]));
        if let Some(found) = world_object(reader, &object, None) {
            objects.entry(cell).or_default().push(found);
        }
    }
    (read, objects)
}

/// The rectangle that holds `cells`, as the centre and the half side the
/// readers of objects and land take.
fn square_of(read: &BTreeSet<Cell>) -> ([f32; 2], f32) {
    let (west, east) = bounds(read.iter().map(|c| c.0));
    let (south, north) = bounds(read.iter().map(|c| c.1));
    let width = f64::from(east - west + 1) * CELL;
    let height = f64::from(north - south + 1) * CELL;
    // A rectangle that is not square is read as the square around it. Cell
    // numbers are small, so the conversions to `f32` lose nothing.
    #[allow(clippy::cast_possible_truncation)]
    (
        [
            (f64::from(west) * CELL + width / 2.0) as f32,
            (f64::from(south) * CELL + height / 2.0) as f32,
        ],
        (width.max(height) / 2.0 - 1.0).max(1.0) as f32,
    )
}

/// How far apart, in cells, two groups of cells may lie and still be read
/// in one rectangle: a rectangle is read through every plugin, which costs
/// the same however few cells are wanted of it.
const CLUSTER_GAP: i32 = 6;

/// The bounding box of cells: west, east, south, north.
fn box_of(cells: &BTreeSet<Cell>) -> (i32, i32, i32, i32) {
    let (west, east) = bounds(cells.iter().map(|c| c.0));
    let (south, north) = bounds(cells.iter().map(|c| c.1));
    (west, east, south, north)
}

/// `cells` cut into groups that lie together, each to be read in one
/// rectangle: neighbours (also by a corner) are one group, and groups whose
/// boxes are within [`CLUSTER_GAP`] cells of each other are one.
fn clusters_of(cells: &BTreeSet<Cell>) -> Vec<BTreeSet<Cell>> {
    let mut left: BTreeSet<Cell> = cells.clone();
    let mut groups: Vec<BTreeSet<Cell>> = Vec::new();
    while let Some(first) = left.pop_first() {
        let mut group = BTreeSet::from([first]);
        let mut open = vec![first];
        while let Some((x, y)) = open.pop() {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    let near = (x.saturating_add(dx), y.saturating_add(dy));
                    if left.remove(&near) {
                        group.insert(near);
                        open.push(near);
                    }
                }
            }
        }
        groups.push(group);
    }
    loop {
        let boxes: Vec<(i32, i32, i32, i32)> = groups.iter().map(box_of).collect();
        let pair = (0..groups.len()).find_map(|a| {
            ((a + 1)..groups.len()).find_map(|b| {
                let (one, two) = (boxes.get(a)?, boxes.get(b)?);
                let apart_x = (one.0 - two.1).max(two.0 - one.1);
                let apart_y = (one.2 - two.3).max(two.2 - one.3);
                (apart_x <= CLUSTER_GAP && apart_y <= CLUSTER_GAP).then_some((a, b))
            })
        });
        let Some((a, b)) = pair else {
            break;
        };
        let other = groups.swap_remove(b);
        if let Some(group) = groups.get_mut(a) {
            group.extend(other);
        }
    }
    groups.sort();
    groups
}

impl SetupReader {
    /// Adds what the game alone has to the cells `wanted` of one worldspace
    /// that do not have it yet: a read of the official plugins for these cells
    /// only, in a few rectangles.
    fn read_official_world(&mut self, world: &str, data: &mut PlaceData, wanted: &BTreeSet<Cell>) {
        let todo: BTreeSet<Cell> = wanted
            .iter()
            .copied()
            .filter(|cell| data.cells.get(cell).is_none_or(|d| d.official.is_none()))
            .collect();
        if todo.is_empty() {
            return;
        }
        let world_id = world_id_of(
            data.cells.values().flat_map(|cell| cell.navmeshes.iter()),
            world,
        );
        let mut read = OfficialRead::default();
        let mut objects: BTreeMap<Cell, Vec<WorldObject>> = BTreeMap::new();
        for part in clusters_of(&todo) {
            let mut around = Around::default();
            around
                .worlds
                .entry(world.to_owned())
                .or_default()
                .extend(part.iter().copied());
            let (centre, radius) = square_of(&part);
            let (found, found_objects) =
                read_game_alone(&mut self.official, world, &around, centre, radius);
            read.navmeshes.extend(found.navmeshes);
            read.ground.extend(found.ground);
            // A rectangle also holds cells of its neighbours' groups: each cell's
            // objects come from the group the cell belongs to.
            for (cell, list) in found_objects {
                if part.contains(&cell) {
                    objects.entry(cell).or_default().extend(list);
                }
            }
        }
        read.ground
            .retain(|cell| world_id.as_ref().is_none_or(|id| &cell.worldspace == id));
        attach_official(&mut data.cells, read, &objects, &todo);
    }

    /// Reads what the cells of one worldspace hold. The cells to judge are
    /// [`PlaceData::scope`] of the result.
    #[allow(clippy::too_many_lines)]
    fn read_world(&mut self, world: &str, choice: &CellChoice) -> PlaceData {
        // 1. The navigation meshes, with the cells to look in.
        let mut around = Around::default();
        let cells = around.worlds.entry(world.to_owned()).or_default();
        match choice {
            // The ring too: its land is part of what a cell is judged against.
            CellChoice::Cells(set) => cells.extend(ring(set)),
            CellChoice::WithNavmesh | CellChoice::TouchedByMods => {
                for x in -SEARCH_RADIUS..SEARCH_RADIUS {
                    for y in -SEARCH_RADIUS..SEARCH_RADIUS {
                        cells.insert((x, y));
                    }
                }
            }
        }
        // The land of the game alone, where the scope asks whether a mod
        // changed it: a pass over the worldspaces, cells and land only, far
        // cheaper than the batch read of the game's meshes and objects, which
        // is made later for the cells that need it (`read_official`).
        let mut game_ground_cells: Vec<GroundCell> = if matches!(choice, CellChoice::TouchedByMods)
        {
            self.official.ground(&around)
        } else {
            Vec::new()
        };
        {
            let (near, destinations, anchors) = self.reader.navmeshes_anchored(&around);
            let mut data: BTreeMap<Cell, CellData> = BTreeMap::new();
            let NearHidden { navmeshes, ground } = near;
            // A worldspace that stands on the land of another (a city on
            // Tamriel's) has cells with the same numbers: only what belongs to
            // the world itself counts, its land and its meshes (and what
            // stands there: the cities are other places).
            let world_id = world_id_of(navmeshes.iter(), world);
            let own_land =
                |cell: &GroundCell| world_id.as_ref().is_none_or(|id| &cell.worldspace == id);
            let own_place = |place: &Place| match (place, &world_id) {
                (Place::Exterior { worldspace }, Some(id)) => worldspace == id,
                _ => true,
            };
            game_ground_cells.retain(own_land);
            let (destinations, anchors) = (
                destinations
                    .into_iter()
                    .filter(|found| own_place(&found.place))
                    .collect::<Vec<_>>(),
                anchors
                    .into_iter()
                    .filter(|found| own_place(&found.place))
                    .collect::<Vec<_>>(),
            );
            for shape in navmeshes
                .into_iter()
                .filter(|shape| own_place(&shape.place))
            {
                let Some(vertex) = shape.vertices.first() else {
                    continue;
                };
                let cell = cell_of_point(f64::from(vertex[0]), f64::from(vertex[1]));
                data.entry(cell).or_default().navmeshes.push(shape);
            }
            for cell_ground in ground.into_iter().filter(own_land) {
                let key = (cell_ground.x, cell_ground.y);
                data.entry(key).or_default().ground = Some(cell_ground);
            }
            for destination in destinations {
                let cell = cell_of_point(
                    f64::from(destination.position[0]),
                    f64::from(destination.position[1]),
                );
                if let Some(cell_data) = data.get_mut(&cell) {
                    cell_data.destinations.push(destination);
                }
            }

            // 2. The cells that could be judged: those with a mesh the game uses.
            let game_ground: BTreeMap<Cell, &GroundCell> = game_ground_cells
                .iter()
                .map(|cell| ((cell.x, cell.y), cell))
                .collect();
            let candidates: BTreeSet<Cell> = data
                .iter()
                .filter(|(cell, data)| {
                    data.has_navmesh()
                        && match choice {
                            CellChoice::Cells(set) => set.contains(cell),
                            _ => true,
                        }
                })
                .map(|(cell, _)| *cell)
                .collect();
            if candidates.is_empty() {
                return PlaceData::default();
            }

            // 3. The objects and the land, one pass over the rectangle of the
            //    candidates and the ring around them.
            let read = ring(&candidates);
            let (west, east) = bounds(read.iter().map(|c| c.0));
            let (south, north) = bounds(read.iter().map(|c| c.1));
            let width = f64::from(east - west + 1) * CELL;
            let height = f64::from(north - south + 1) * CELL;
            // A rectangle that is not square is read as the square around it;
            // what lies outside the cells wanted is dropped just below. Cell
            // numbers are small, so the conversions to `f32` lose nothing.
            #[allow(clippy::cast_possible_truncation)]
            let (centre, radius) = (
                [
                    (f64::from(west) * CELL + width / 2.0) as f32,
                    (f64::from(south) * CELL + height / 2.0) as f32,
                ],
                (width.max(height) / 2.0 - 1.0).max(1.0) as f32,
            );
            let objects = self.reader.objects(world, centre, radius);
            let lands = self.reader.land(world, centre, radius);
            for land in &lands {
                let cell = (land.x, land.y);
                if read.contains(&cell) {
                    data.entry(cell).or_default().land = land_hash(land);
                }
            }
            drop(lands);
            for anchor in anchors {
                let cell =
                    cell_of_point(f64::from(anchor.position[0]), f64::from(anchor.position[1]));
                if read.contains(&cell) {
                    data.entry(cell).or_default().anchors.push(anchor);
                }
            }
            for object in objects {
                let cell =
                    cell_of_point(f64::from(object.position[0]), f64::from(object.position[1]));
                if !read.contains(&cell) {
                    continue;
                }
                let Some(base) = self.reader.base(&object.base).cloned() else {
                    continue;
                };
                let Some(placed) = placed_object(&object, None) else {
                    continue;
                };
                data.entry(cell).or_default().objects.push(WorldObject {
                    object: placed,
                    model: (!base.passable && !base.model.is_empty()).then(|| base.model.clone()),
                    bounds: base.bounds,
                    kind: base.kind,
                    passable: base.passable,
                });
            }
            for cell in data.values_mut() {
                cell.objects.sort_by(|a, b| a.object.id.cmp(&b.object.id));
            }

            // 4. The cells to judge, and nothing beyond their ring.
            let core: BTreeSet<Cell> = match choice {
                CellChoice::TouchedByMods => candidates
                    .iter()
                    .copied()
                    .filter(|cell| {
                        data.get(cell).is_some_and(|d| {
                            // A mod that only changes the land counts too: its
                            // land can lie over the game's meshes.
                            d.ground.as_ref() != game_ground.get(cell).copied()
                                || d.navmeshes
                                    .iter()
                                    .any(|shape| !self.game.is_official(&shape.plugin))
                                || d.objects.iter().any(|o| {
                                    !o.passable
                                        && o.model.is_some()
                                        && !self.game.is_official(o.object.owner())
                                })
                        })
                    })
                    .collect(),
                _ => candidates,
            };
            let wanted = ring(&core);
            data.retain(|cell, _| wanted.contains(cell));
            PlaceData {
                cells: data,
                scope: core,
            }
        }
    }

    fn read_interior(&mut self, name: &str) -> PlaceData {
        let Some(cell_id) = self.reader.interior_cell(name) else {
            return PlaceData::default();
        };
        let mut around = Around::default();
        around.interiors.insert(cell_id.clone());
        let (near, destinations, anchors) = self.reader.navmeshes_anchored(&around);
        let mut official_read = read_official(&self.official, &around);
        // An inside cell is its own world: its cell is (0, 0).
        for found in &mut official_read.navmeshes {
            found.0 = (0, 0);
        }
        let mut cell = CellData {
            navmeshes: near.navmeshes,
            destinations,
            anchors,
            ..CellData::default()
        };
        for object in self.reader.interior(name) {
            let Some(base) = self.reader.base(&object.base).cloned() else {
                continue;
            };
            let Some(placed) = placed_object(&object, Some(&cell_id)) else {
                continue;
            };
            cell.objects.push(WorldObject {
                object: placed,
                model: (!base.passable && !base.model.is_empty()).then(|| base.model.clone()),
                bounds: base.bounds,
                kind: base.kind,
                passable: base.passable,
            });
        }
        cell.objects.sort_by(|a, b| a.object.id.cmp(&b.object.id));
        let mut game_objects: BTreeMap<Cell, Vec<WorldObject>> = BTreeMap::new();
        for object in self.official.interior(name) {
            if let Some(found) = world_object(&mut self.official, &object, Some(&cell_id)) {
                game_objects.entry((0, 0)).or_default().push(found);
            }
        }
        let mut data = PlaceData::default();
        if !cell.navmeshes.is_empty() {
            data.scope.insert((0, 0));
        }
        data.cells.insert((0, 0), cell);
        attach_official(
            &mut data.cells,
            official_read,
            &game_objects,
            &BTreeSet::from([(0, 0)]),
        );
        data
    }
}

/// The smallest and the largest of some numbers; `(0, 0)` for none.
fn bounds(values: impl Iterator<Item = i32>) -> (i32, i32) {
    values
        .fold(None, |found: Option<(i32, i32)>, value| match found {
            None => Some((value, value)),
            Some((low, high)) => Some((low.min(value), high.max(value))),
        })
        .unwrap_or((0, 0))
}

impl WorldReader for SetupReader {
    fn read(&mut self, scope: &WorldScope) -> WorldSnapshot {
        let mut snapshot = WorldSnapshot {
            stamp: self.stamp(),
            ..WorldSnapshot::default()
        };
        for (place, choice) in &scope.places {
            let data = match place {
                PlaceKey::World(name) => self.read_world(name, choice),
                PlaceKey::Interior(name) => self.read_interior(name),
            };
            if !data.cells.is_empty() {
                snapshot.places.insert(place.clone(), data);
            }
        }
        snapshot.approx_bytes = approx_bytes(&snapshot);
        snapshot
    }

    fn read_official(
        &mut self,
        snapshot: &mut WorldSnapshot,
        wanted: &BTreeMap<PlaceKey, BTreeSet<Cell>>,
    ) {
        for (place, cells) in wanted {
            let Some(data) = snapshot.places.get_mut(place) else {
                continue;
            };
            // An inside cell has it from the read already.
            if let PlaceKey::World(name) = place {
                self.read_official_world(name, data, cells);
            }
        }
        snapshot.approx_bytes = approx_bytes(snapshot);
    }

    fn stamp(&self) -> String {
        let mut hasher = Hasher128::new();
        for (name, path) in &self.plugins {
            hasher.text(&name.to_lowercase());
            if let Ok(metadata) = std::fs::metadata(path) {
                hasher.number(metadata.len());
                let modified = metadata
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_nanos());
                hasher.bytes(&modified.to_le_bytes());
            }
        }
        hasher.finish().to_string()
    }
}

/// A rough size of what was read, in bytes: the figures of the
/// measurements per triangle, object and land cell.
fn approx_bytes(snapshot: &WorldSnapshot) -> u64 {
    let mut bytes: u64 = 0;
    for place in snapshot.places.values() {
        for cell in place.cells.values() {
            for shape in &cell.navmeshes {
                bytes += shape.vertices.len() as u64 * 12 + shape.triangles.len() as u64 * 72;
            }
            bytes += cell.objects.len() as u64 * 320;
            bytes += cell.destinations.len() as u64 * 160;
            bytes += cell.anchors.len() as u64 * 160;
            bytes += cell
                .ground
                .as_ref()
                .map_or(0, |g: &GroundCell| g.heights.len() as u64 * 4);
        }
    }
    bytes
}

/// The cells and the ring of cells around them.
fn ring(cells: &BTreeSet<Cell>) -> BTreeSet<Cell> {
    let mut all = BTreeSet::new();
    for &(x, y) in cells {
        for dx in -1..=1 {
            for dy in -1..=1 {
                all.insert((x.saturating_add(dx), y.saturating_add(dy)));
            }
        }
    }
    all
}
