//! The reader of the real setup (ADR 0124): one serial read of the plugins
//! for the whole scope, cut into cells, and the model surfaces from the
//! game's files. Only reads.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{GroundCell, NearHidden};
use mallet_core::facts::objects::{Place, PlacedObject};
use mallet_game_bethesda::Game;
use mallet_game_bethesda::area::{AreaObject, AreaReader, CellLand};
use mallet_game_bethesda::ingest::VirtualData;
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::walkways::Around;

use super::hash::{Hash128, Hasher128};
use super::models::ModelSource;
use super::snapshot::{Cell, CellData, PlaceData, PlaceKey, WorldObject, WorldSnapshot};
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
        Some(Self {
            game,
            reader: AreaReader::open(game, &game_dir, options.local_dir.as_deref()),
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

impl SetupReader {
    /// Reads what the cells of one worldspace hold. The cells to judge are
    /// [`PlaceData::scope`] of the result.
    #[allow(clippy::too_many_lines)]
    fn read_world(&mut self, world: &str, choice: &CellChoice) -> PlaceData {
        // 1. The navigation meshes, with the cells to look in.
        let mut around = Around::default();
        let cells = around.worlds.entry(world.to_owned()).or_default();
        match choice {
            CellChoice::Cells(set) => cells.extend(set.iter().copied()),
            CellChoice::WithNavmesh | CellChoice::TouchedByMods => {
                for x in -SEARCH_RADIUS..SEARCH_RADIUS {
                    for y in -SEARCH_RADIUS..SEARCH_RADIUS {
                        cells.insert((x, y));
                    }
                }
            }
        }
        let (near, destinations, anchors) = self.reader.navmeshes_anchored(&around);
        let mut data: BTreeMap<Cell, CellData> = BTreeMap::new();
        let NearHidden { navmeshes, ground } = near;
        for shape in navmeshes {
            let Some(vertex) = shape.vertices.first() else {
                continue;
            };
            let cell = cell_of_point(f64::from(vertex[0]), f64::from(vertex[1]));
            data.entry(cell).or_default().navmeshes.push(shape);
        }
        for cell_ground in ground {
            if let Some(cell_data) = data.get_mut(&(cell_ground.x, cell_ground.y)) {
                cell_data.ground = Some(cell_ground);
            }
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
            let cell = cell_of_point(f64::from(anchor.position[0]), f64::from(anchor.position[1]));
            if read.contains(&cell) {
                data.entry(cell).or_default().anchors.push(anchor);
            }
        }
        for object in objects {
            let cell = cell_of_point(f64::from(object.position[0]), f64::from(object.position[1]));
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
                        d.navmeshes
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

    fn read_interior(&mut self, name: &str) -> PlaceData {
        let Some(cell_id) = self.reader.interior_cell(name) else {
            return PlaceData::default();
        };
        let mut around = Around::default();
        around.interiors.insert(cell_id.clone());
        let (near, destinations, anchors) = self.reader.navmeshes_anchored(&around);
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
        let mut data = PlaceData::default();
        if !cell.navmeshes.is_empty() {
            data.scope.insert((0, 0));
        }
        data.cells.insert((0, 0), cell);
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
