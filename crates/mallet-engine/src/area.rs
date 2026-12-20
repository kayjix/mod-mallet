//! A place of a worldspace up close (ADR 0038): everything placed around a
//! point, by the game and by mods, with the meshes and textures to draw it,
//! and the ground they stand on (ADR 0041).
//! Only reads.

use std::sync::{Arc, Mutex};

use mallet_core::ObjectRef;
use mallet_core::action_places::ActionPlace;
use mallet_core::encoding::base64;
use mallet_core::mesh::{
    AreaCharacter, AreaLand, AreaMarker, AreaObject, AreaObjects, GameVersion, LandCell,
    LandQuarter, LandTextureLayer, LodMesh,
};
use mallet_game_bethesda::area::AreaReader;
use mallet_game_bethesda::files;
use mallet_game_bethesda::land_textures::{LandTextures, Quarter};
use mallet_game_bethesda::lod_library::LodLibrary;

use crate::ScanOptions;
use crate::lod::{mesh_of, picture_of};
use crate::mesh::{floats, texture_path};

/// The largest distance around a point that is read, in game units: three
/// cells in each direction.
const MAX_RADIUS: f32 = 3.0 * 4096.0;

/// The plugins of the setup last asked about, by game and folder.
static READER: Mutex<Option<(String, Arc<Mutex<AreaReader>>)>> = Mutex::new(None);

/// Every mesh and texture of the setup last asked about.
static FILES: Mutex<Option<(String, Arc<LodLibrary>)>> = Mutex::new(None);

/// The landscape textures of the setup last asked about (ADR 0047).
static LAND_TEXTURES: Mutex<Option<(String, Arc<LandTextures>)>> = Mutex::new(None);

/// The pictures of textures sent to the window lately, by setup, path and
/// size, oldest first: a place next to the last one uses most of the same
/// textures, and unpacking, shrinking and encoding one costs more than
/// handing over what was made.
static PICTURES: Mutex<Pictures> = Mutex::new(Pictures {
    kept: std::collections::VecDeque::new(),
    bytes: 0,
});

/// How many bytes of pictures are kept at most.
const PICTURES_KEPT: usize = 128 * 1024 * 1024;

/// What [`PICTURES`] holds.
struct Pictures {
    kept: std::collections::VecDeque<(String, Arc<String>)>,
    bytes: usize,
}

/// A key for the setup `options` describe.
pub(crate) fn setup_key(options: &ScanOptions) -> Option<String> {
    let (game, game_dir) = options.known_game()?;
    Some(format!(
        "{}|{}|{}",
        game.id(),
        game_dir.display(),
        options
            .local_dir
            .as_deref()
            .map_or_else(String::new, |dir| dir.display().to_string())
    ))
}

/// Forgets the plugins, files and landscape textures read for the 3D views,
/// so that they are read anew from the setup as it now is.
pub(crate) fn forget() {
    if let Ok(mut kept) = READER.lock() {
        *kept = None;
    }
    if let Ok(mut kept) = FILES.lock() {
        *kept = None;
    }
    if let Ok(mut kept) = LAND_TEXTURES.lock() {
        *kept = None;
    }
    if let Ok(mut pictures) = PICTURES.lock() {
        pictures.kept.clear();
        pictures.bytes = 0;
    }
}

pub(crate) fn reader(options: &ScanOptions) -> Option<Arc<Mutex<AreaReader>>> {
    let key = setup_key(options)?;
    let mut kept = READER.lock().ok()?;
    if let Some((known, reader)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(reader));
    }
    let (game, game_dir) = options.known_game()?;
    let view = crate::managers::GameView::of(options);
    let local_dir = view.local_dir(options);
    let reader = Arc::new(Mutex::new(AreaReader::open_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
    )));
    *kept = Some((key, Arc::clone(&reader)));
    Some(reader)
}

pub(crate) fn library(options: &ScanOptions) -> Option<Arc<LodLibrary>> {
    let key = setup_key(options)?;
    let mut kept = FILES.lock().ok()?;
    if let Some((known, library)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(library));
    }
    let (game, game_dir) = options.known_game()?;
    let started = std::time::Instant::now();
    let view = crate::managers::GameView::of(options);
    let local_dir = view.local_dir(options);
    let library = Arc::new(LodLibrary::with_prefixes_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
        &["meshes/".to_owned(), "textures/".to_owned()],
    ));
    if !library.unreadable().is_empty() {
        tracing::warn!(unreadable = ?library.unreadable(), "meshes and textures: some archives or the load order not read");
    }
    tracing::info!(
        elapsed_ms = started.elapsed().as_millis(),
        "meshes and textures found"
    );
    *kept = Some((key, Arc::clone(&library)));
    Some(library)
}

/// Everything with a model placed within `radius` game units (at most
/// three cells) of `centre` in the worldspace `world`. `None` if the
/// setup cannot be read.
pub fn area_objects(
    options: &ScanOptions,
    world: &str,
    centre: [f32; 2],
    radius: f32,
) -> Option<AreaObjects> {
    let started = std::time::Instant::now();
    let radius = radius.clamp(256.0, MAX_RADIUS);
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let placed = reader.objects(world, centre, radius);
    let actions = action_places(&mut reader, &placed);
    let markers = markers_of(&mut reader, &placed);
    let characters = characters_of(&mut reader, world, centre, radius);
    let unreadable = unreadable_of(options, &reader);
    let objects = drawable(&mut reader, placed);
    tracing::info!(
        world,
        objects = objects.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read a place up close"
    );
    Some(AreaObjects {
        world: world.to_owned(),
        centre,
        radius,
        objects,
        actions,
        characters,
        markers,
        unreadable,
    })
}

/// Everything with a model placed in the interior cell whose editor ID is
/// `cell` (ADR 0042), in the shape of an area: `world` is the cell, and
/// `centre` and `radius` frame what is placed in it. `None` if the setup
/// cannot be read or has no such cell.
pub fn interior_objects(options: &ScanOptions, cell: &str) -> Option<AreaObjects> {
    let started = std::time::Instant::now();
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let placed = reader.interior(cell);
    if placed.is_empty() {
        tracing::info!(cell, "interior cell not found or empty");
        return None;
    }
    let actions = action_places(&mut reader, &placed);
    let unreadable = unreadable_of(options, &reader);
    let objects = drawable(&mut reader, placed);
    let (centre, radius) = frame(&objects);
    tracing::info!(
        cell,
        objects = objects.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read an interior cell"
    );
    Some(AreaObjects {
        world: cell.to_owned(),
        centre,
        radius,
        objects,
        actions,
        characters: Vec::new(),
        markers: Vec::new(),
        unreadable,
    })
}

/// What could not be read for a place: the plugins whose furniture was not
/// read whole, and the archives or load order of the meshes and textures.
fn unreadable_of(options: &ScanOptions, reader: &AreaReader) -> Vec<String> {
    let mut found: Vec<String> = reader.actions_unreadable().to_vec();
    if let Some(library) = library(options) {
        found.extend(library.unreadable().iter().cloned());
    }
    found
}

/// The editor IDs of the interior cells of the setup, sorted, for finding a
/// place by name (package 6). `None` if the setup cannot be read.
pub fn interior_cells(options: &ScanOptions) -> Option<Vec<String>> {
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    Some(reader.interior_names())
}

/// The middle of the objects, east and north, and how far they reach from
/// it in either direction, in game units.
fn frame(objects: &[AreaObject]) -> ([f32; 2], f32) {
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for object in objects {
        for (axis, value) in object.position.iter().take(2).enumerate() {
            if let (Some(low), Some(high)) = (low.get_mut(axis), high.get_mut(axis)) {
                *low = low.min(*value);
                *high = high.max(*value);
            }
        }
    }
    if objects.is_empty() {
        return ([0.0, 0.0], 0.0);
    }
    let [west, south] = low;
    let [east, north] = high;
    (
        [f32::midpoint(west, east), f32::midpoint(south, north)],
        ((east - west).max(north - south) / 2.0).max(256.0),
    )
}

/// The places among `placed` where characters do something (ADR 0069):
/// furniture and idle markers, drawn or not.
fn action_places(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    placed: &[mallet_game_bethesda::area::AreaObject],
) -> Vec<ActionPlace> {
    placed
        .iter()
        .filter_map(|object| {
            let base = reader.action_base(&object.base)?.clone();
            let drawn = reader.base(&object.base).is_some();
            Some(ActionPlace {
                object: ObjectRef {
                    plugin: object.id.plugin.clone(),
                    local_id: object.id.local_id,
                },
                plugin: object.plugin.clone(),
                kind: base.kind,
                idle_marker: base.idle_marker,
                drawn,
                name: base.name,
                base: base.editor_id,
                position: object.position,
                rotation: object.rotation,
                links: links_of(&object.links),
            })
        })
        .collect()
}

/// The placed objects that can be drawn, with their models.
fn drawable(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    placed: Vec<mallet_game_bethesda::area::AreaObject>,
) -> Vec<AreaObject> {
    placed
        .into_iter()
        .filter_map(|object| {
            let (model, name) = {
                let base = reader.base(&object.base)?;
                (base.model.clone(), base.name.clone())
            };
            let game = object.game.map(|game| GameVersion {
                plugin: game.plugin,
                swapped: game.base.is_some(),
                model: game
                    .base
                    .and_then(|base| reader.base(&base).map(|base| base.model.clone())),
                moved: game.moved,
                position: game.position,
                rotation: game.rotation,
                scale: game.scale,
            });
            Some(AreaObject {
                id: ObjectRef {
                    plugin: object.id.plugin,
                    local_id: object.id.local_id,
                },
                plugin: object.plugin,
                model,
                name,
                position: object.position,
                rotation: object.rotation,
                scale: object.scale,
                anchored: object.anchored,
                game,
            })
        })
        .collect()
}

/// The bytes of a file of the setup as the game uses it.
fn file(options: &ScanOptions, path: &str) -> Option<Vec<u8>> {
    library(options)?.read(path).or_else(|| {
        let (game, game_dir) = options.known_game()?;
        files::versions(game, &game_dir, options.local_dir.as_deref(), path)
            .pop()
            .map(|version| version.bytes)
    })
}

/// The mesh at `path` below the data directory, in its own units, with
/// its textures named by path.
pub fn area_mesh(options: &ScanOptions, path: &str) -> Option<LodMesh> {
    let bytes = file(options, path)?;
    Some(mesh_of(&bytes, [0.0, 0.0]))
}

/// The texture at `path` below the data directory as a PNG `data:` address
/// no wider or higher than `max_side`.
pub fn area_texture(options: &ScanOptions, path: &str, max_side: u32) -> Option<String> {
    let key = format!("{}|{path}|{max_side}", setup_key(options)?);
    if let Ok(pictures) = PICTURES.lock()
        && let Some((_, picture)) = pictures.kept.iter().find(|(known, _)| *known == key)
    {
        return Some(picture.as_str().to_owned());
    }
    let bytes = file(options, &texture_path(path))?;
    let picture = picture_of(&bytes, max_side)?;
    if let Ok(mut pictures) = PICTURES.lock()
        && picture.len() <= PICTURES_KEPT / 4
    {
        pictures.bytes = pictures.bytes.saturating_add(picture.len());
        pictures.kept.push_back((key, Arc::new(picture.clone())));
        while pictures.bytes > PICTURES_KEPT
            && let Some((_, old)) = pictures.kept.pop_front()
        {
            pictures.bytes = pictures.bytes.saturating_sub(old.len());
        }
    }
    Some(picture)
}

/// The game's own icon, read from its program on this machine, as a `data:`
/// address: what the window shows on the choice that keeps the game's
/// version of a place (ADR 0117). Nothing of it ships with Mod Mallet.
/// `None` where the program or its icon cannot be read.
pub fn game_icon(options: &ScanOptions) -> Option<String> {
    let (game, game_dir) = options.known_game()?;
    let file = std::fs::File::open(game_dir.join(game.executable())).ok()?;
    let mut program = mallet_game_bethesda::pe::PeFile::open(std::io::BufReader::new(file))?;
    let icon = program.icon()?;
    // A picture stored as PNG inside the icon is shown as it is.
    let png = icon
        .get(22..)
        .filter(|picture| picture.starts_with(&[0x89, b'P', b'N', b'G']));
    Some(match png {
        Some(picture) => format!("data:image/png;base64,{}", base64(picture)),
        None => format!("data:image/x-icon;base64,{}", base64(&icon)),
    })
}

/// The ground of the outside cells within `radius` game units (at most
/// three cells) of `centre` in the worldspace `world`, in the version the
/// game uses (ADR 0041); the same cells [`area_objects`] reads. `None` if
/// the setup cannot be read.
pub fn area_land(
    options: &ScanOptions,
    world: &str,
    centre: [f32; 2],
    radius: f32,
) -> Option<AreaLand> {
    land_within(options, world, centre, radius.clamp(256.0, MAX_RADIUS))
}

/// The most cells across (the larger side of the bounds) of a worldspace
/// whose whole land is read at once. The window asks only for worlds with
/// few land cells (`WHOLE_LAND_CELLS`); what is read is the land that
/// exists, not the square of the bounds, so a small world with wide bounds
/// is read as well.
const MAX_WORLD_SIDE: i64 = 256;

/// The ground of every outside cell within `bounds` (west, south, east,
/// north) of the worldspace `world`, for drawing a world that has no level
/// of detail from its land. `None` if the setup cannot be read
/// or the bounds are more than 256 cells across.
pub fn world_land(options: &ScanOptions, world: &str, bounds: [i32; 4]) -> Option<AreaLand> {
    let [west, south, east, north] = bounds;
    let columns = i64::from(east) - i64::from(west) + 1;
    let rows = i64::from(north) - i64::from(south) + 1;
    if !bounds_fit(columns, rows) {
        return None;
    }
    // A square of cells around the middle that ends just inside the
    // bounds' edges.
    let side = cells_to_units(columns.max(rows));
    let centre = [
        cells_to_units(i64::from(west)) + side / 2.0,
        cells_to_units(i64::from(south)) + side / 2.0,
    ];
    land_within(options, world, centre, side / 2.0 - 1.0)
}

/// Whether bounds `columns` by `rows` cells are sensible to read whole.
fn bounds_fit(columns: i64, rows: i64) -> bool {
    columns > 0 && rows > 0 && columns.max(rows) <= MAX_WORLD_SIDE
}

/// Game units across `cells` cells.
#[allow(clippy::cast_precision_loss)]
fn cells_to_units(cells: i64) -> f32 {
    // Worldspaces span at most a few hundred cells: exact in a float.
    (cells * 4096) as f32
}

/// The ground of the cells within `radius` game units of `centre`.
fn land_within(
    options: &ScanOptions,
    world: &str,
    centre: [f32; 2],
    radius: f32,
) -> Option<AreaLand> {
    let started = std::time::Instant::now();
    let reader = reader(options)?;
    let mut reader = reader.lock().ok()?;
    let textures = land_textures(options);
    let cells: Vec<LandCell> = reader
        .land(world, centre, radius)
        .into_iter()
        .map(|cell| LandCell {
            x: cell.x,
            y: cell.y,
            heights: base64(&floats(&cell.heights)),
            colours: cell.colours.as_deref().map_or_default(base64),
            water: cell.water,
            quarters: textures
                .as_deref()
                .map_or_else(Vec::new, |textures| painted(textures, &cell.quarters)),
        })
        .collect();
    tracing::info!(
        world,
        cells = cells.len(),
        elapsed_ms = started.elapsed().as_millis(),
        "read the land of a place up close"
    );
    let unreadable = textures
        .as_deref()
        .map_or_else(Vec::new, |textures| textures.unreadable().to_vec());
    Some(AreaLand {
        world: world.to_owned(),
        cells,
        unreadable,
    })
}

/// The quarters of a cell with their landscape textures named by the
/// colour texture each uses (ADR 0047). Layers whose texture has no colour
/// texture are left out.
fn painted(textures: &LandTextures, quarters: &[Quarter]) -> Vec<LandQuarter> {
    let path = |id| textures.colour(id).map(texture_path);
    quarters
        .iter()
        .map(|quarter| LandQuarter {
            base: quarter.base.as_ref().and_then(path),
            layers: quarter
                .layers
                .iter()
                .filter_map(|layer| {
                    Some(LandTextureLayer {
                        texture: path(&layer.texture)?,
                        opacity: base64(&layer.opacity),
                    })
                })
                .collect(),
        })
        .collect()
}

/// The landscape textures of the setup `options` describe, read once.
pub(crate) fn land_textures(options: &ScanOptions) -> Option<Arc<LandTextures>> {
    let key = setup_key(options)?;
    let mut kept = LAND_TEXTURES.lock().ok()?;
    if let Some((known, textures)) = kept.as_ref()
        && *known == key
    {
        return Some(Arc::clone(textures));
    }
    let (game, game_dir) = options.known_game()?;
    let started = std::time::Instant::now();
    let view = crate::managers::GameView::of(options);
    let local_dir = view.local_dir(options);
    let textures = Arc::new(LandTextures::open_in(
        game,
        &game_dir,
        local_dir.as_deref(),
        &view.virtual_data,
    ));
    if !textures.unreadable().is_empty() {
        tracing::warn!(unreadable = ?textures.unreadable(), "landscape textures: some plugins not read whole");
    }
    tracing::info!(
        elapsed_ms = started.elapsed().as_millis(),
        "landscape textures read"
    );
    *kept = Some((key, Arc::clone(&textures)));
    Some(textures)
}

/// The references an object is linked to, as the window names them.
fn links_of(links: &[mallet_core::facts::RecordId]) -> Vec<ObjectRef> {
    links
        .iter()
        .map(|link| ObjectRef {
            plugin: link.plugin.clone(),
            local_id: link.local_id,
        })
        .collect()
}

/// The markers among `placed` that the game does not draw and that are not
/// places where characters do something (those are in [`action_places`]).
fn markers_of(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    placed: &[mallet_game_bethesda::area::AreaObject],
) -> Vec<AreaMarker> {
    placed
        .iter()
        .filter(|object| {
            reader.is_marker(&object.base) && reader.action_base(&object.base).is_none()
        })
        .map(|object| AreaMarker {
            object: ObjectRef {
                plugin: object.id.plugin.clone(),
                local_id: object.id.local_id,
            },
            plugin: object.plugin.clone(),
            position: object.position,
            rotation: object.rotation,
            links: links_of(&object.links),
        })
        .collect()
}

/// The characters placed within `radius` of `centre`, with who they are
/// and what they do.
fn characters_of(
    reader: &mut mallet_game_bethesda::area::AreaReader,
    world: &str,
    centre: [f32; 2],
    radius: f32,
) -> Vec<AreaCharacter> {
    reader
        .characters(world, centre, radius)
        .into_iter()
        .map(|character| {
            let object = character.object;
            let base = character.base;
            AreaCharacter {
                object: ObjectRef {
                    plugin: object.id.plugin.clone(),
                    local_id: object.id.local_id,
                },
                plugin: object.plugin,
                who: base.as_ref().and_then(|base| base.name.clone()),
                base: base.as_ref().and_then(|base| base.editor_id.clone()),
                doing: base.and_then(|base| base.package),
                position: object.position,
                rotation: object.rotation,
                links: links_of(&object.links),
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_world_with_wide_bounds_is_read_whole() {
        // 100 by 40 cells of bounds: the square of the larger side is far
        // beyond a thousand, yet the world has few land cells.
        assert!(bounds_fit(100, 40));
        assert!(bounds_fit(256, 1));
        assert!(!bounds_fit(257, 1));
        assert!(!bounds_fit(0, 5));
        assert!(!bounds_fit(5, -1));
    }
}
