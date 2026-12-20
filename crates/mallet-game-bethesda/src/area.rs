//! Everything placed around a point of a worldspace, by every plugin, in
//! the version the game uses: the objects of the game itself as well as
//! those of mods. For looking at a place closely (ADR 0038).
//!
//! Only the blocks of cells around the point are read from each plugin;
//! the rest of the worldspace is skipped without being unpacked. The
//! models of the base objects are read once and kept. The objects of an
//! interior cell are read by [`AreaReader::interior`] (ADR 0042). Nothing
//! is written.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use mallet_core::facts::RecordId;
use mallet_core::grid::cell_of;
use mallet_formats_bethesda::plugin::{self, GroupLabel, Record, Signature, group_type};

use crate::cells::{cell_position, holds_any, holds_within, land_parent, world_of};
use crate::game::Game;
use crate::ingest;
use crate::read_ahead::read_ahead;
use crate::records::{
    FLAG_DELETED, FLAG_INITIALLY_DISABLED, FLAG_PERSISTENT, FLAG_VISIBLE_WHEN_DISTANT, editor_id,
    floats, model_path, record_id, spelt_name, whole,
};
use crate::terrain;

mod characters;
mod interior;
mod placed;
pub use characters::{AreaCharacter, NpcBase};
pub use placed::PlacedIndex;

/// The base objects that can be seen in the world, with a model.
const MODEL_TYPES: [Signature; 19] = [
    *b"STAT", *b"MSTT", *b"SCOL", *b"TREE", *b"FURN", *b"CONT", *b"DOOR", *b"ACTI", *b"FLOR",
    *b"LIGH", *b"MISC", *b"WEAP", *b"ARMO", *b"BOOK", *b"ALCH", *b"INGR", *b"KEYM", *b"SLGM",
    *b"AMMO",
];

/// The base objects that do not stop paths: items that lie about, lights and
/// plants. The Creation Kit lays paths around the world and not around them.
const NOT_IN_THE_WAY: [Signature; 11] = [
    *b"LIGH", *b"MISC", *b"WEAP", *b"ARMO", *b"BOOK", *b"ALCH", *b"INGR", *b"KEYM", *b"SLGM",
    *b"AMMO", *b"FLOR",
];

/// A base object as far as drawing it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseModel {
    /// Its model, below the data directory (`meshes/...`), lower case.
    pub model: String,
    /// The name players see, or else the internal one.
    pub name: Option<String>,
    /// The box around its model, as the record gives it (`OBND`), for the
    /// kinds of objects whose box is solid (see [`box_is_solid`]): its shape
    /// where the model cannot be read (ADR 0096).
    pub bounds: Option<mallet_core::facts::objects::Bounds>,
    /// What kind of base object it is.
    pub kind: Option<mallet_core::facts::objects::BaseKind>,
    /// Whether it is an item, a light or a plant: something characters
    /// walk through or push aside, that the Creation Kit lays no path
    /// around.
    pub passable: bool,
}

/// One object placed near the point.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaObject {
    /// The reference; its plugin is the one that placed it first.
    pub id: RecordId,
    /// The plugin whose version the game uses, as the load order spells it.
    pub plugin: String,
    /// What is placed.
    pub base: RecordId,
    /// Where, in game units.
    pub position: [f32; 3],
    /// Turned about the x, y and z axes, in radians.
    pub rotation: [f32; 3],
    /// The size relative to the base object.
    pub scale: f32,
    /// Whether the game relies on it being there: it is persistent (other
    /// things refer to it) or part of the distant view.
    pub anchored: bool,
    /// The worldspace it stands in, which may be a city on the land of
    /// the one asked for; `None` inside.
    pub world: Option<RecordId>,
    /// For an object of the game that a mod moved, turned, resized or
    /// swapped for another base object: how the game itself has it.
    pub game: Option<GameVersion>,
    /// The objects it is linked to (`XLKR`): a marker linked to the boat
    /// it belongs to.
    pub links: Vec<RecordId>,
}

/// How the game itself has an object that a mod changed.
#[derive(Debug, Clone, PartialEq)]
pub struct GameVersion {
    /// The game's own plugin whose version this is, as the load order
    /// spells it: what bringing it back takes back (ADR 0117).
    pub plugin: String,
    /// The game's base object, where the mod swapped it for another one.
    pub base: Option<RecordId>,
    /// Whether the mod moved, turned or resized it, by the measures of
    /// the scan (see [`crate::objects`]).
    pub moved: bool,
    /// Where the game puts it, in game units.
    pub position: [f32; 3],
    /// How the game turns it about the x, y and z axes, in radians.
    pub rotation: [f32; 3],
    /// Its size in the game, relative to the base object.
    pub scale: f32,
}

/// The ground of one outside cell near the point, in the version the game
/// uses (ADR 0041).
#[derive(Debug, Clone, PartialEq)]
pub struct CellLand {
    /// The cell's column.
    pub x: i32,
    /// The cell's row.
    pub y: i32,
    /// The heights of 33 rows of 33 points, in game units; the southern
    /// row first, each from west to east. Neighbouring cells share their
    /// edge.
    pub heights: Vec<f32>,
    /// The colours of the same points, three bytes each, if the land has
    /// them.
    pub colours: Option<Vec<u8>>,
    /// The textures of its four quarters, south-west first (ADR 0047).
    pub quarters: Vec<crate::land_textures::Quarter>,
    /// The height of the water over the cell, where it has water.
    pub water: Option<f32>,
}

/// The cells (west, east, south, north) around a point.
type Cells = (i32, i32, i32, i32);

/// What a pass reads of each plugin: the worldspaces with what is placed
/// in them, their cells and their land.
const PASS: plugin::Request<'static> = plugin::Request {
    flat: &[],
    nested: &[*b"WRLD"],
    nested_records: &[*b"WRLD", *b"REFR", *b"ACHR", *b"CELL", *b"LAND"],
    nested_overrides: &[],
};

/// What one pass over the plugins found around a point. Objects and land
/// are asked for one after the other; the second asks takes its part
/// from here instead of reading every plugin again.
#[derive(Debug, Default)]
struct Pass {
    world: String,
    cells: Cells,
    /// The worldspace asked for, if a plugin has it.
    host: Option<RecordId>,
    objects: Option<HashMap<RecordId, Option<AreaObject>>>,
    land: Option<Vec<CellLand>>,
    /// The placed characters (`ACHR`), asked for like the objects.
    characters: Option<Vec<AreaObject>>,
    /// What tells the worlds on the host's land apart, whatever area is
    /// read: see [`WorldRank`].
    ranks: HashMap<RecordId, WorldRank>,
    /// The objects the game starts with switched off, which are not among
    /// `objects`.
    off: HashSet<RecordId>,
}

/// How a world that stands on its host's land counts when it and others
/// place the same object at the same spot: a world the player can travel
/// to (a city) before one made for a scene of a quest, which the game
/// flags as one the player cannot travel to, then the larger one by its
/// corners. Neither depends on the area read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorldRank {
    /// Whether the player cannot fast travel there: a world of a scene.
    pub scene: bool,
    /// How many cells its corners span, as a negative number, so that the
    /// larger world sorts first; 0 where they are not known.
    pub smaller: i64,
}

/// The plugins of a setup, for reading areas of its worldspaces.
#[derive(Debug, Default)]
pub struct AreaReader {
    /// The game, to tell its own plugins.
    game: Game,
    /// The active plugins in load order: name and file.
    plugins: Vec<(String, PathBuf)>,
    /// The models of base objects, once read.
    models: Option<HashMap<RecordId, BaseModel>>,
    /// The base objects that are markers, which have no model to draw.
    markers: Option<HashSet<RecordId>>,
    /// The characters names and what they do, once read.
    npcs: Option<HashMap<RecordId, NpcBase>>,
    /// The part of the last pass not yet asked for.
    last: Option<Pass>,
    /// The interior cells of every plugin by editor ID, once listed.
    interiors: Option<HashMap<String, interior::Interior>>,
    /// The furniture and idle markers of every plugin, once read (ADR 0069).
    actions: Option<HashMap<RecordId, crate::action_places::ActionBase>>,
    /// The plugins whose furniture could not be read, once it was read.
    actions_unreadable: Vec<String>,
    /// Every plugin each active plugin builds on, once read (ADR 0093).
    ancestry: Option<Ancestry>,
}

/// Which plugins each active plugin builds on: its masters, and theirs.
#[derive(Debug, Clone, Default)]
pub struct Ancestry {
    /// By plugin in lower case, its masters and theirs in lower case.
    built_on: HashMap<String, HashSet<String>>,
}

impl Ancestry {
    /// The ancestry of plugins whose own masters are `masters`, by name.
    pub fn new(masters: &HashMap<String, Vec<String>>) -> Self {
        let lower: HashMap<String, Vec<String>> = masters
            .iter()
            .map(|(plugin, masters)| {
                (
                    plugin.to_lowercase(),
                    masters.iter().map(|master| master.to_lowercase()).collect(),
                )
            })
            .collect();
        let built_on = lower
            .keys()
            .map(|plugin| {
                let mut seen: HashSet<String> = HashSet::new();
                let mut open: Vec<&String> = lower.get(plugin).into_iter().flatten().collect();
                while let Some(master) = open.pop() {
                    if seen.insert(master.clone()) {
                        open.extend(lower.get(master).into_iter().flatten());
                    }
                }
                (plugin.clone(), seen)
            })
            .collect();
        Self { built_on }
    }

    /// Whether `plugin` has `master` among its masters, directly or
    /// through other masters. Case does not matter.
    pub fn builds_on(&self, plugin: &str, master: &str) -> bool {
        self.built_on
            .get(&plugin.to_lowercase())
            .is_some_and(|masters| masters.contains(&master.to_lowercase()))
    }
}

impl AreaReader {
    /// The active plugins of `game` in `game_dir`; `local_dir` holds
    /// `plugins.txt`, as for [`ingest::read_setup`].
    pub fn open(game: Game, game_dir: &Path, local_dir: Option<&Path>) -> Self {
        Self::open_in(game, game_dir, local_dir, &ingest::VirtualData::default())
    }

    /// [`Self::open`] for a setup whose data directory a mod manager extends
    /// with the folders of `virtual_data` (ADR 0064).
    pub fn open_in(
        game: Game,
        game_dir: &Path,
        local_dir: Option<&Path>,
        virtual_data: &ingest::VirtualData,
    ) -> Self {
        let plugins = ingest::active_plugin_files_in(game, game_dir, local_dir, virtual_data);
        Self {
            game,
            plugins,
            models: None,
            markers: None,
            npcs: None,
            last: None,
            interiors: None,
            actions: None,
            actions_unreadable: Vec::new(),
            ancestry: None,
        }
    }

    /// The same setup with only the game's own plugins, in their order:
    /// what the game ships, whatever mods are installed. Nothing read so
    /// far is kept.
    #[must_use]
    pub fn official_only(&self) -> Self {
        Self {
            game: self.game,
            plugins: self
                .plugins
                .iter()
                .filter(|(name, _)| self.game.is_official(name))
                .cloned()
                .collect(),
            ..Self::default()
        }
    }

    /// Which plugins each active plugin builds on. The first call reads
    /// every plugin's header.
    pub fn ancestry(&mut self) -> &Ancestry {
        self.ancestry.get_or_insert_with(|| {
            let masters: HashMap<String, Vec<String>> = self
                .plugins
                .iter()
                .filter_map(|(name, path)| {
                    let file = File::open(path).ok()?;
                    let read = plugin::read(&mut BufReader::new(file), &[]).ok()?;
                    Some((name.clone(), read.header.masters))
                })
                .collect();
            Ancestry::new(&masters)
        })
    }

    /// The model of a base object, if it has one that can be seen. The
    /// first call reads the base objects of every plugin.
    pub fn base(&mut self, id: &RecordId) -> Option<&BaseModel> {
        self.read_bases();
        self.models.as_ref()?.get(id)
    }

    /// Whether a base object is a marker (an X marker, a spawn point, a
    /// heading marker): placed in the world, never drawn. The first call
    /// reads the base objects of every plugin.
    pub fn is_marker(&mut self, id: &RecordId) -> bool {
        self.read_bases();
        self.markers
            .as_ref()
            .is_some_and(|markers| markers.contains(id))
    }

    fn read_bases(&mut self) {
        if self.models.is_none() {
            let (models, markers) = read_models(&self.plugins);
            self.models = Some(models);
            self.markers = Some(markers);
        }
    }

    /// The plugins whose furniture and idle markers could not be read, or
    /// only in part, as far as [`Self::action_base`] has read them.
    pub fn actions_unreadable(&self) -> &[String] {
        &self.actions_unreadable
    }

    /// What characters do at a base object, if it is furniture or an idle
    /// marker (ADR 0069). The first call reads those of every plugin.
    pub fn action_base(&mut self, id: &RecordId) -> Option<&crate::action_places::ActionBase> {
        if self.actions.is_none() {
            let (actions, unreadable) = crate::action_places::read_with_failures(&self.plugins);
            self.actions = Some(actions);
            self.actions_unreadable = unreadable;
        }
        self.actions.as_ref()?.get(id)
    }

    /// The objects in the worldspace named `world` (its internal name, such
    /// as `Tamriel`) and in the cities on its land whose position lies
    /// within `radius` game units of `centre` in both directions. The
    /// world's own stand-ins for a city are left out where the city's
    /// objects are drawn ([`leave_out_stand_ins`]).
    pub fn objects(&mut self, world: &str, centre: [f32; 2], radius: f32) -> Vec<AreaObject> {
        let cells = cells_around(centre, radius);
        let (host, ranks, found) = self.part(world, cells, |pass| {
            pass.objects
                .take()
                .map(|found| (pass.host.clone(), pass.ranks.clone(), found))
        });
        let mut placed: Vec<AreaObject> = found.into_values().flatten().collect();
        if let Some(host) = host {
            self.read_bases();
            let models = self.models.get_or_insert_with(HashMap::new);
            placed = leave_out_stand_ins(
                placed,
                &host,
                |base| models.get(base).map(|base| base.model.as_str()),
                |world| ranks.get(world).copied().unwrap_or_default(),
            );
        }
        let within = |object: &AreaObject| {
            (object.position[0] - centre[0]).abs() <= radius
                && (object.position[1] - centre[1]).abs() <= radius
        };
        let mut objects: Vec<AreaObject> = placed.into_iter().filter(within).collect();
        objects.sort_by(|a, b| a.id.cmp(&b.id));
        objects
    }

    /// As [`Self::objects`], for the objects in the cells `cells` only,
    /// however far apart they lie: only the blocks that hold one of them or
    /// a neighbour of one are read, so a few scattered cells cost far less
    /// than the rectangle round them.
    pub fn objects_in(&mut self, world: &str, cells: &BTreeSet<(i32, i32)>) -> Vec<AreaObject> {
        // The twins of a city's and its host's objects lie a few units apart,
        // across a cell's edge too: the cells around are read as well.
        let mut reach: BTreeSet<(i32, i32)> = BTreeSet::new();
        for &(x, y) in cells {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    reach.insert((x.saturating_add(dx), y.saturating_add(dy)));
                }
            }
        }
        let bounds = (
            reach.iter().map(|c| c.0).min().unwrap_or(0),
            reach.iter().map(|c| c.0).max().unwrap_or(0),
            reach.iter().map(|c| c.1).min().unwrap_or(0),
            reach.iter().map(|c| c.1).max().unwrap_or(0),
        );
        let mut pass = self.pass_where(world, bounds, &|group| holds_any(group, &reach), &|cell| {
            reach.contains(&cell)
        });
        let host = pass.host.clone();
        let ranks = std::mem::take(&mut pass.ranks);
        let mut placed: Vec<AreaObject> = pass
            .objects
            .take()
            .into_iter()
            .flat_map(HashMap::into_values)
            .flatten()
            .collect();
        if let Some(host) = host {
            self.read_bases();
            let models = self.models.get_or_insert_with(HashMap::new);
            placed = leave_out_stand_ins(
                placed,
                &host,
                |base| models.get(base).map(|base| base.model.as_str()),
                |world| ranks.get(world).copied().unwrap_or_default(),
            );
        }
        let mut objects: Vec<AreaObject> = placed
            .into_iter()
            .filter(|object| {
                cells.contains(&(cell_of(object.position[0]), cell_of(object.position[1])))
            })
            .collect();
        objects.sort_by(|a, b| a.id.cmp(&b.id));
        objects
    }

    /// The objects within `radius` game units of `centre` in both directions
    /// that the game starts with switched off, by their enable parent or
    /// their own flag: [`Self::objects`] leaves them out.
    pub fn switched_off(
        &mut self,
        world: &str,
        centre: [f32; 2],
        radius: f32,
    ) -> HashSet<RecordId> {
        let cells = cells_around(centre, radius);
        self.part(world, cells, |pass| Some(pass.off.clone()))
    }

    /// The navigation meshes and the ground of the cells `around`, every
    /// plugin's version (ADR 0051).
    pub fn navmeshes(
        &self,
        around: &crate::walkways::Around,
    ) -> mallet_core::facts::navmeshes::NearHidden {
        crate::walkways::read_plugins(&self.plugins, around)
    }

    /// The ground of the cells `around` alone, as the last plugin has it:
    /// the same as [`Self::navmeshes`] returns, without reading the meshes.
    pub fn ground(
        &self,
        around: &crate::walkways::Around,
    ) -> Vec<mallet_core::facts::navmeshes::GroundCell> {
        crate::walkways::read_plugins_ground(&self.plugins, around)
    }

    /// The navigation meshes and the ground of the cells `around`, every
    /// plugin's version, and the places characters walk to there (ADR
    /// 0059).
    pub fn navmeshes_with_destinations(
        &self,
        around: &crate::walkways::Around,
    ) -> (
        mallet_core::facts::navmeshes::NearHidden,
        Vec<mallet_core::facts::navmeshes::PlacedDestination>,
    ) {
        crate::walkways::read_plugins_with_destinations(&self.plugins, around)
    }

    /// As [`Self::navmeshes_with_destinations`], and the things no cut of
    /// the paths may come close to: placed activators, where placed
    /// characters start and markers.
    pub fn navmeshes_anchored(
        &self,
        around: &crate::walkways::Around,
    ) -> (
        mallet_core::facts::navmeshes::NearHidden,
        Vec<mallet_core::facts::navmeshes::PlacedDestination>,
        Vec<mallet_core::facts::navmeshes::PlacedAnchor>,
    ) {
        crate::walkways::read_plugins_anchored(&self.plugins, around)
    }

    /// As [`Self::navmeshes_to_repair_with_destinations`], and the things no
    /// cut of the paths may come close to.
    pub fn navmeshes_to_repair_anchored(
        &self,
        around: &crate::walkways::Around,
    ) -> (
        mallet_core::facts::navmeshes::NearHidden,
        Vec<mallet_core::facts::navmeshes::PlacedDestination>,
        Vec<mallet_core::facts::navmeshes::PlacedAnchor>,
    ) {
        crate::walkways::read_plugins_anchored(&self.without_own(), around)
    }

    /// The records of the navigation meshes in `repaired`, repaired, from
    /// the cells `around` (ADR 0058), as the plugins other than Mod Mallet's own
    /// have them.
    pub fn navmesh_records(
        &self,
        around: &crate::walkways::Around,
        repaired: &[crate::navmesh_records::Repaired<'_>],
    ) -> Vec<crate::navmesh_records::NavmeshRecord> {
        crate::navmesh_records::repaired_records(&self.without_own(), around, repaired)
    }

    /// The records of the new navigation meshes `created` (ADR 0119), for the
    /// plugin named `own`, in the cells the plugins other than Mod Mallet's
    /// own have.
    pub fn created_records(
        &self,
        created: &[crate::navmesh_created::Created<'_>],
        own: &str,
    ) -> Vec<crate::navmesh_records::NavmeshRecord> {
        crate::navmesh_created::created_records(&self.without_own(), created, own)
    }

    /// The navigation meshes and the ground of the cells `around`, every
    /// version but those of Mod Mallet's own plugins, and the places
    /// characters walk to there: what a repair between mods starts from
    /// (ADR 0093).
    pub fn navmeshes_to_repair_with_destinations(
        &self,
        around: &crate::walkways::Around,
    ) -> (
        mallet_core::facts::navmeshes::NearHidden,
        Vec<mallet_core::facts::navmeshes::PlacedDestination>,
    ) {
        crate::walkways::read_plugins_with_destinations(&self.without_own(), around)
    }

    /// As [`Self::navmeshes_to_repair_with_destinations`], and which
    /// triangles of each mesh the plugins flag as water (characters swim
    /// there).
    pub fn navmeshes_to_repair_swimming(
        &self,
        around: &crate::walkways::Around,
    ) -> (
        mallet_core::facts::navmeshes::NearHidden,
        Vec<mallet_core::facts::navmeshes::PlacedDestination>,
        crate::walkways::Swimming,
    ) {
        crate::walkways::read_plugins_swimming(&self.without_own(), around)
    }

    /// The navigation meshes and the ground of the cells `around`, every
    /// version but those of Mod Mallet's own plugins (ADR 0058): what a repair
    /// starts from, so that it never repairs its own copy.
    pub fn navmeshes_to_repair(
        &self,
        around: &crate::walkways::Around,
    ) -> mallet_core::facts::navmeshes::NearHidden {
        crate::walkways::read_plugins(&self.without_own(), around)
    }

    /// The active plugins without any of Mod Mallet's own plugins of moves
    /// and paths (ADR 0070, 0099): what a repair of paths starts from, so
    /// that it never repairs its own copy, and what the plugin of paths
    /// copies its cells and worldspaces from, so that it never names a plugin
    /// of moves as a master while that plugin may copy from it in turn.
    pub fn without_own(&self) -> Vec<(String, PathBuf)> {
        self.plugins
            .iter()
            .filter(|(name, _)| !crate::swap::is_own_plugin(name))
            .cloned()
            .collect()
    }

    /// The ground of the outside cells of the worldspace named `world`
    /// that reach within `radius` game units of `centre` in both
    /// directions: the same cells [`AreaReader::objects`] reads. Cells
    /// without land are left out.
    pub fn land(&mut self, world: &str, centre: [f32; 2], radius: f32) -> Vec<CellLand> {
        let cells = cells_around(centre, radius);
        let mut land = self.part(world, cells, |pass| pass.land.take());
        land.sort_by_key(|cell| (cell.y, cell.x));
        land
    }

    /// The characters placed (`ACHR`) in the worldspace named `world` and
    /// in the cities on its land within `radius` game units of `centre` in
    /// both directions, with who they are and what they do. Characters the
    /// game starts with switched off are left out.
    pub fn characters(&mut self, world: &str, centre: [f32; 2], radius: f32) -> Vec<AreaCharacter> {
        let cells = cells_around(centre, radius);
        let placed = self.part(world, cells, |pass| pass.characters.take());
        if self.npcs.is_none() {
            self.npcs = Some(characters::read_npcs(&self.plugins));
        }
        let npcs = self.npcs.as_ref();
        let mut found: Vec<AreaCharacter> = placed
            .into_iter()
            .filter(|object| {
                (object.position[0] - centre[0]).abs() <= radius
                    && (object.position[1] - centre[1]).abs() <= radius
            })
            .map(|object| {
                let base = npcs.and_then(|npcs| npcs.get(&object.base)).cloned();
                AreaCharacter { object, base }
            })
            .collect();
        found.sort_by(|a, b| a.object.id.cmp(&b.object.id));
        found
    }

    /// The part `part` of a pass over `cells` of `world`: from the last
    /// pass if it is still there, else from a new one, whose other part is
    /// kept for the next ask.
    fn part<T: Default>(
        &mut self,
        world: &str,
        cells: Cells,
        part: impl Fn(&mut Pass) -> Option<T>,
    ) -> T {
        if let Some(found) = self.take(world, cells, &part) {
            return found;
        }
        let mut pass = self.pass(world, cells);
        let found = part(&mut pass).unwrap_or_default();
        self.last = Some(pass);
        found
    }

    /// The part `part` of the last pass, if it read `cells` of `world` and
    /// the part has not been taken yet.
    fn take<T>(
        &mut self,
        world: &str,
        cells: Cells,
        part: impl FnOnce(&mut Pass) -> Option<T>,
    ) -> Option<T> {
        let pass = self.last.as_mut()?;
        if pass.cells != cells || !pass.world.eq_ignore_ascii_case(world) {
            return None;
        }
        let taken = part(pass);
        if pass.objects.is_none() && pass.land.is_none() && pass.characters.is_none() {
            self.last = None;
        }
        taken
    }

    /// The active plugins whose placed objects are read: all but Mod
    /// Mallet's own plugins of moves. The views draw each move from the
    /// decisions where the object stands without it (ADR 0060); read from
    /// the plugin as well, a move would be drawn twice.
    fn placing_plugins(&self) -> impl Iterator<Item = (usize, &(String, PathBuf))> {
        self.plugins
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| !crate::swap::is_moves_plugin(name))
    }

    /// Reads the objects and the land of `cells` of `world` from every
    /// plugin, later plugins replacing earlier ones. Objects the game
    /// starts with switched off are left out.
    fn pass(&self, world: &str, cells: Cells) -> Pass {
        let (west, east, south, north) = cells;
        self.pass_where(
            world,
            cells,
            &|group| holds_within(group, cells),
            &|(x, y)| x >= west && x <= east && y >= south && y <= north,
        )
    }

    /// As [`Self::pass`], for any set of cells: `descend` says which blocks
    /// may hold one, `inside` which cells' land is kept; `cells` is the
    /// rectangle round them, which a later ask is compared with.
    #[allow(clippy::too_many_lines)]
    fn pass_where(
        &self,
        world: &str,
        cells: Cells,
        descend: &(dyn Fn(GroupLabel) -> bool + Sync),
        inside: &dyn Fn((i32, i32)) -> bool,
    ) -> Pass {
        let mut world_id: Option<RecordId> = None;
        // The worldspaces that use this one's land, such as its cities.
        let mut children: HashSet<RecordId> = HashSet::new();
        let mut ranks: HashMap<RecordId, WorldRank> = HashMap::new();
        let mut found: HashMap<RecordId, Option<AreaObject>> = HashMap::new();
        let mut placed_characters: HashMap<RecordId, Option<AreaObject>> = HashMap::new();
        let mut switches = Switches::default();
        let mut game_versions = GameVersions::default();
        let mut land: HashMap<(i32, i32), CellLand> = HashMap::new();
        let mut waters = Waters::default();
        // The plugins are read side by side and taken in in load order: what
        // one says depends on those before it.
        let plugins: Vec<&(String, PathBuf)> =
            self.placing_plugins().map(|(_, each)| each).collect();
        read_ahead(
            &plugins,
            |(_, path)| {
                let file = File::open(path).ok()?;
                plugin::read_request_where(&mut BufReader::new(file), &PASS, descend).ok()
            },
            |(name, _), read| {
                let Some(Some(read)) = read else {
                    return;
                };
                let masters = &read.header.masters;
                // The cells of this plugin in the world, to place its land.
                let mut positions: HashMap<RecordId, (i32, i32)> = HashMap::new();
                for record in &read.records {
                    match &record.signature {
                        b"WRLD" => {
                            let this = record_id(record.form_id, masters, name);
                            if world_id.as_ref() == Some(&this) {
                                waters.note_world(record);
                            }
                            if world_id.is_none()
                                && editor_id(record)
                                    .is_some_and(|id| id.eq_ignore_ascii_case(world))
                            {
                                world_id = Some(this);
                                waters.note_world(record);
                            } else if world_id.is_some()
                                && land_parent(record, masters, name) == world_id
                            {
                                // A city inside its walls stands on this world's
                                // land; its objects are part of the place.
                                let child = record_id(record.form_id, masters, name);
                                ranks.insert(child.clone(), world_rank(record));
                                children.insert(child);
                            }
                        }
                        b"REFR" => {
                            let id = record_id(record.form_id, masters, name);
                            // Any object read may switch one of the place's
                            // objects on or off, wherever it stands.
                            switches.note(record, masters, name, &id);
                            let Some(in_world) = world_of(record, masters, name) else {
                                continue;
                            };
                            if world_id.as_ref() != Some(&in_world) && !children.contains(&in_world)
                            {
                                continue;
                            }
                            let object =
                                area_object(record, masters, name, id.clone()).map(|object| {
                                    AreaObject {
                                        world: Some(in_world),
                                        ..object
                                    }
                                });
                            game_versions.note(self.game, name, &id, object.as_ref());
                            found.insert(id, object);
                        }
                        b"ACHR" => {
                            // A placed character: read like an object, kept apart.
                            let id = record_id(record.form_id, masters, name);
                            switches.note(record, masters, name, &id);
                            let Some(in_world) = world_of(record, masters, name) else {
                                continue;
                            };
                            if world_id.as_ref() != Some(&in_world) && !children.contains(&in_world)
                            {
                                continue;
                            }
                            let character =
                                area_object(record, masters, name, id.clone()).map(|object| {
                                    AreaObject {
                                        world: Some(in_world),
                                        ..object
                                    }
                                });
                            placed_characters.insert(id, character);
                        }
                        b"CELL" => {
                            if world_id.is_some()
                                && world_of(record, masters, name) == world_id
                                && let Some(position) = cell_position(record)
                            {
                                positions
                                    .insert(record_id(record.form_id, masters, name), position);
                                waters.note_cell(position, record);
                            }
                        }
                        b"LAND" => {
                            if world_id.is_none() || world_of(record, masters, name) != world_id {
                                continue;
                            }
                            let Some(position) = land_position(record, masters, name, &positions)
                                .filter(|position| inside(*position))
                            else {
                                continue;
                            };
                            match cell_land(record, position) {
                                Some(mut cell) => {
                                    cell.quarters =
                                        crate::land_textures::quarters(record, masters, name);
                                    land.insert(position, cell);
                                }
                                None if record.flags & FLAG_DELETED != 0 => {
                                    land.remove(&position);
                                }
                                None => {}
                            }
                        }
                        _ => {}
                    }
                }
            },
        );
        waters.give(&mut land);
        let off = switches.leave_out_off(&mut found);
        switches.leave_out_off(&mut placed_characters);
        game_versions.mark(self.game, &mut found);
        Pass {
            world: world.to_owned(),
            cells,
            host: world_id,
            objects: Some(found),
            land: Some(land.into_values().collect()),
            characters: Some(placed_characters.into_values().flatten().collect()),
            ranks,
            off,
        }
    }
}

/// The water the world's record and its cells give, later plugins
/// replacing earlier ones.
#[derive(Debug, Default)]
struct Waters {
    /// The height the world's record gives its cells without their own.
    world: Option<f32>,
    /// Whether each cell has water, and the height it sets itself.
    cells: HashMap<(i32, i32), (bool, Option<f32>)>,
}

impl Waters {
    fn note_world(&mut self, record: &Record) {
        if let Some(water) = terrain::world_water(record) {
            self.world = Some(water);
        }
    }

    fn note_cell(&mut self, position: (i32, i32), record: &Record) {
        self.cells.insert(position, terrain::cell_water(record));
    }

    /// Sets the water over the land of the cells that have it.
    fn give(&self, land: &mut HashMap<(i32, i32), CellLand>) {
        for (position, cell) in land {
            cell.water = self
                .cells
                .get(position)
                .filter(|(has_water, _)| *has_water)
                .and_then(|(_, own)| own.or(self.world));
        }
    }
}

/// How close, in game units along each axis, an object of a city stands
/// to its host's object with the same model for the two to be one thing
/// seen from two worlds.
const TWIN_DISTANCE: f32 = 16.0;

/// What tells a world on its host's land apart (see [`WorldRank`]).
fn world_rank(record: &Record) -> WorldRank {
    // The world's flags: 0x02, the player cannot fast travel there.
    const NO_FAST_TRAVEL: u8 = 0x02;
    let flags = record
        .first(b"DATA")
        .and_then(|data| data.first().copied())
        .unwrap_or_default();
    let cells = terrain::corner_bounds(record).map_or(0, |[west, south, east, north]| {
        (i64::from(east) - i64::from(west) + 1) * (i64::from(north) - i64::from(south) + 1)
    });
    WorldRank {
        scene: flags & NO_FAST_TRAVEL != 0,
        smaller: -cells,
    }
}

/// The cell a land record belongs to, from the cells read before it.
fn land_position(
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    positions: &HashMap<RecordId, (i32, i32)>,
) -> Option<(i32, i32)> {
    record
        .groups
        .iter()
        .find(|group| group.group_type == group_type::CELL_CHILDREN)
        .and_then(|group| positions.get(&record_id(group.label, masters, plugin_name)))
        .copied()
}

/// Whether `model` is a reduced model made to be seen from afar, by the
/// game's naming: its file name ends in `lod`, maybe followed by a number
/// (`wrbreezehome01lod.nif`, `whinnlandlod02.nif`), or `lod` follows the
/// two or three letters of a city's kit (`wrlodwindowglow01.nif`).
pub fn is_reduced_model(model: &str) -> bool {
    let file = model.rsplit(['/', '\\']).next().unwrap_or(model);
    let stem = file.split('.').next().unwrap_or(file).to_ascii_lowercase();
    let ends = stem
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '_')
        .ends_with("lod");
    let after_kit = stem.find("lod").is_some_and(|at| {
        (2..=3).contains(&at)
            && stem
                .get(..at)
                .is_some_and(|kit| kit.chars().all(|c| c.is_ascii_alphabetic()))
    });
    ends || after_kit
}

/// The objects `placed` without the stand-ins the worldspace `host` keeps
/// for the cities on its land, and without the copies worlds on the same
/// land keep of each other.
///
/// A walled city is a worldspace of its own on its host's land (Whiterun
/// on Tamriel's). So that the city can be seen from outside its walls, the
/// host places stand-ins where the city stands: reduced models of its
/// houses and its ground (`wrbreezehome01lod.nif`,
/// `wrplainsdistrictterrainlod.nif`) and copies of its walls. Worlds made
/// for a scene of a quest copy the city once more (Windhelm's
/// `WindhelmPitWorldspace`). Drawn together, the copies stand in each other
/// and the reduced ground lies over the streets.
///
/// So, in the cells where a child world places objects, an object of the
/// host whose model is a reduced one ([`is_reduced_model`]) is left out.
/// And where several of these worlds place an object with the same model
/// at the same spot, one is kept: that of the first world by `world_rank_of`
/// ([`WorldRank`]), of worlds alike the one with the most objects read,
/// the host's last, so that which copy is drawn and picked does not
/// depend on where the area is read. `model_of` gives a base object's
/// model.
pub fn leave_out_stand_ins<'a>(
    placed: Vec<AreaObject>,
    host: &RecordId,
    model_of: impl Fn(&RecordId) -> Option<&'a str>,
    world_rank_of: impl Fn(&RecordId) -> WorldRank,
) -> Vec<AreaObject> {
    let cell = |object: &AreaObject| (cell_of(object.position[0]), cell_of(object.position[1]));
    let in_child = |object: &AreaObject| object.world.as_ref().is_some_and(|world| world != host);
    let child_cells: HashSet<(i32, i32)> = placed
        .iter()
        .filter(|object| in_child(object))
        .map(cell)
        .collect();
    if child_cells.is_empty() {
        return placed;
    }
    // Which world's copy is kept: the child worlds by their rank, then by
    // how much they place here, then the host.
    let mut counts: HashMap<&RecordId, usize> = HashMap::new();
    for world in placed.iter().filter_map(|object| object.world.as_ref()) {
        *counts.entry(world).or_default() += 1;
    }
    let mut worlds: Vec<(&RecordId, usize)> = counts.into_iter().collect();
    worlds.sort_by(|(a, count_a), (b, count_b)| {
        (*a == host)
            .cmp(&(*b == host))
            .then_with(|| world_rank_of(a).cmp(&world_rank_of(b)))
            .then(count_b.cmp(count_a))
            .then(a.cmp(b))
    });
    let rank_of = |object: &AreaObject| {
        object
            .world
            .as_ref()
            .and_then(|world| worlds.iter().position(|(known, _)| *known == world))
            .unwrap_or(usize::MAX)
    };
    let mut spots: HashMap<&str, Vec<(usize, [f32; 3])>> = HashMap::new();
    for object in &placed {
        if let Some(model) = model_of(&object.base) {
            spots
                .entry(model)
                .or_default()
                .push((rank_of(object), object.position));
        }
    }
    let left_out = |object: &AreaObject| {
        let Some(model) = model_of(&object.base) else {
            return false;
        };
        if !in_child(object) && child_cells.contains(&cell(object)) && is_reduced_model(model) {
            return true;
        }
        let rank = rank_of(object);
        spots.get(model).is_some_and(|spots| {
            spots.iter().any(|(other, spot)| {
                *other < rank
                    && spot
                        .iter()
                        .zip(object.position)
                        .all(|(a, b)| (a - b).abs() <= TWIN_DISTANCE)
            })
        })
    };
    let kept: Vec<bool> = placed.iter().map(|object| !left_out(object)).collect();
    placed
        .into_iter()
        .zip(kept)
        .filter_map(|(object, keep)| keep.then_some(object))
        .collect()
}

/// How far a chain of enable parents is followed before it counts as a
/// circle.
const MAX_PARENTS: usize = 32;

/// Reference flag of an enable parent (`XESP`): the object is switched on
/// while its parent is off, and off while it is on.
const XESP_OPPOSITE: u8 = 0x01;

/// How a placed object is switched on or off when the game starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Switch {
    /// Switched off by its own flag.
    off: bool,
    /// The object it is switched on and off with (its enable parent), and
    /// whether the opposite way.
    parent: Option<(RecordId, bool)>,
}

/// The game's own versions of the objects read, to tell which of them a
/// mod moved, turned, resized or swapped for another base object, as the
/// scan does ([`crate::objects`]).
#[derive(Debug, Default)]
pub(super) struct GameVersions(HashMap<RecordId, AreaObject>);

impl GameVersions {
    /// Notes the version of the object `id` read from `plugin` if that is
    /// one of the game's own plugins of `game`; a later one replaces it.
    pub(super) fn note(
        &mut self,
        game: Game,
        plugin: &str,
        id: &RecordId,
        object: Option<&AreaObject>,
    ) {
        if !game.is_official(plugin) {
            return;
        }
        match object {
            Some(object) => self.0.insert(id.clone(), object.clone()),
            None => self.0.remove(id),
        };
    }

    /// Marks each object in `found` whose version a mod's plugin made
    /// differ from the game's own with how the game has it.
    pub(super) fn mark(&self, game: Game, found: &mut HashMap<RecordId, Option<AreaObject>>) {
        for object in found.values_mut().flatten() {
            if game.is_official(&object.plugin) {
                continue;
            }
            let Some(original) = self.0.get(&object.id) else {
                continue;
            };
            let base = (original.base != object.base).then(|| original.base.clone());
            let moved = match (pose_of(original), pose_of(object)) {
                (Some(from), Some(now)) => crate::objects::pose_moves(&from, &now),
                _ => false,
            };
            if base.is_some() || moved {
                object.game = Some(GameVersion {
                    plugin: original.plugin.clone(),
                    base,
                    moved,
                    position: original.position,
                    rotation: original.rotation,
                    scale: original.scale,
                });
            }
        }
    }
}

/// Where and how an object stands, in the whole numbers the scan compares.
fn pose_of(object: &AreaObject) -> Option<mallet_core::facts::objects::Pose> {
    let [x, y, z] = object.position;
    let [rx, ry, rz] = object.rotation;
    Some(mallet_core::facts::objects::Pose {
        position: [whole(x)?, whole(y)?, whole(z)?],
        rotation: [
            whole(rx * 1000.0)?,
            whole(ry * 1000.0)?,
            whole(rz * 1000.0)?,
        ],
        scale: whole(object.scale * 1000.0)?,
    })
}

/// The switches of every placed object read, in the version the game uses.
///
/// Many objects are switched on and off by another one, their enable
/// parent: the stages of a house that is built step by step, a farm that
/// a quest restores, the decorations of a feast. Where the parent starts
/// switched off, so do they, although their own flag says nothing.
#[derive(Debug, Default)]
pub(super) struct Switches(HashMap<RecordId, Switch>);

impl Switches {
    /// Notes the switch of the placed object `id` as `record` has it; a
    /// later version replaces an earlier one, a deleted one is forgotten.
    pub(super) fn note(
        &mut self,
        record: &Record,
        masters: &[String],
        plugin: &str,
        id: &RecordId,
    ) {
        if record.flags & FLAG_DELETED != 0 {
            self.0.remove(id);
            return;
        }
        let parent = record.first(b"XESP").and_then(|field| {
            let form_id = u32::from_le_bytes(field.get(..4)?.try_into().ok()?);
            let flags = field.get(4).copied().unwrap_or(0);
            (form_id != 0).then(|| {
                (
                    record_id(form_id, masters, plugin),
                    flags & XESP_OPPOSITE != 0,
                )
            })
        });
        self.0.insert(
            id.clone(),
            Switch {
                off: record.flags & FLAG_INITIALLY_DISABLED != 0,
                parent,
            },
        );
    }

    /// Whether the game starts with the object `id` switched on. An
    /// object, or an enable parent, that was not read counts as switched
    /// on, as does a chain of parents that comes back to itself.
    fn starts_on(&self, id: &RecordId) -> bool {
        let mut current = id;
        // Whether an odd number of opposite links lies between `id` and
        // `current`.
        let mut flipped = false;
        for _ in 0..MAX_PARENTS {
            let Some(switch) = self.0.get(current) else {
                // Not read: its state is unknown. The child is drawn either
                // way, ordinary or opposite: an enable marker is often off
                // at the start (then the opposite child shows), and leaving
                // out an object the game may show hides real collisions.
                return true;
            };
            if switch.off {
                return flipped;
            }
            match &switch.parent {
                None => return !flipped,
                Some((parent, opposite)) => {
                    flipped ^= *opposite;
                    current = parent;
                }
            }
        }
        true
    }

    /// Forgets the objects among `found` that the game starts with
    /// switched off, and says which they were.
    pub(super) fn leave_out_off(
        &self,
        found: &mut HashMap<RecordId, Option<AreaObject>>,
    ) -> HashSet<RecordId> {
        let mut off = HashSet::new();
        for (id, object) in found.iter_mut() {
            if object.is_some() && !self.starts_on(id) {
                *object = None;
                off.insert(id.clone());
            }
        }
        off
    }
}

/// The cells (west, east, south, north) within `radius` game units of
/// `centre` in both directions.
fn cells_around(centre: [f32; 2], radius: f32) -> Cells {
    (
        cell_of(centre[0] - radius),
        cell_of(centre[0] + radius),
        cell_of(centre[1] - radius),
        cell_of(centre[1] + radius),
    )
}

/// The ground a `LAND` record gives the cell at `position`; `None` if it
/// has no heights or is deleted.
fn cell_land(record: &Record, (x, y): (i32, i32)) -> Option<CellLand> {
    if record.flags & FLAG_DELETED != 0 {
        return None;
    }
    let heights = terrain::height_grid(record.first(b"VHGT")?)?;
    let points = terrain::GRID * terrain::GRID;
    let colours = record
        .first(b"VCLR")
        .and_then(|data| data.get(..points * 3))
        .map(<[u8]>::to_vec);
    Some(CellLand {
        x,
        y,
        heights,
        colours,
        quarters: Vec::new(),
        water: None,
    })
}

/// A placed object as the game shows it; `None` where this version
/// deletes or switches it off.
fn area_object(
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    id: RecordId,
) -> Option<AreaObject> {
    if record.flags & (FLAG_DELETED | FLAG_INITIALLY_DISABLED) != 0 {
        return None;
    }
    let base = u32::from_le_bytes(record.first(b"NAME")?.get(..4)?.try_into().ok()?);
    let data = floats(record.first(b"DATA")?.get(..24)?);
    let [x, y, z, rx, ry, rz] = data.as_slice() else {
        return None;
    };
    let scale = match record.first(b"XSCL") {
        Some(field) => *floats(field.get(..4)?).first()?,
        None => 1.0,
    };
    let values = [*x, *y, *z, *rx, *ry, *rz, scale];
    if values.iter().any(|value| !value.is_finite()) || scale <= 0.0 {
        return None;
    }
    Some(AreaObject {
        id,
        plugin: plugin_name.to_owned(),
        base: record_id(base, masters, plugin_name),
        position: [*x, *y, *z],
        rotation: [*rx, *ry, *rz],
        scale,
        anchored: record.flags & (FLAG_PERSISTENT | FLAG_VISIBLE_WHEN_DISTANT) != 0,
        world: None,
        game: None,
        links: links_of(record, masters, plugin_name),
    })
}

/// The objects a placed object is linked to (`XLKR`: a keyword and a
/// reference each).
fn links_of(record: &Record, masters: &[String], plugin_name: &str) -> Vec<RecordId> {
    record
        .subrecords
        .iter()
        .filter(|field| &field.signature == b"XLKR")
        .filter_map(|field| {
            let bytes = field.data.get(4..8).or_else(|| field.data.get(..4))?;
            let form_id = u32::from_le_bytes(<[u8; 4]>::try_from(bytes).ok()?);
            (form_id != 0).then(|| record_id(form_id, masters, plugin_name))
        })
        .collect()
}

/// The models of the base objects of every plugin, in the versions the
/// game uses. Markers, which the game does not show, are left out.
/// Whether the box of a base object of the record type `signature` stands
/// for its shape where the model cannot be read
/// ([`mallet_core::facts::objects::BaseKind::box_is_solid`]). Effects,
/// lights, items and trees fill their box with nothing solid.
pub fn box_is_solid(signature: Signature) -> bool {
    crate::objects::base_kind(signature)
        .is_some_and(mallet_core::facts::objects::BaseKind::box_is_solid)
}

fn read_models(plugins: &[(String, PathBuf)]) -> (HashMap<RecordId, BaseModel>, HashSet<RecordId>) {
    let mut models = HashMap::new();
    let mut markers = HashSet::new();
    read_ahead(
        plugins,
        |(_, path)| {
            let file = File::open(path).ok()?;
            plugin::read(&mut BufReader::new(file), &MODEL_TYPES).ok()
        },
        |(name, _), read| {
            let Some(Some(read)) = read else {
                return;
            };
            let masters = &read.header.masters;
            for record in &read.records {
                let id = record_id(record.form_id, masters, name);
                if record.flags & FLAG_DELETED != 0 {
                    // A deleted base draws nothing, whatever an earlier plugin
                    // gave it.
                    models.remove(&id);
                    markers.remove(&id);
                    continue;
                }
                // What the game does not show: the base of an X marker or a
                // spawn point is placed, but has nothing to draw.
                if model_path(record).is_some_and(|model| model.contains("marker")) {
                    markers.insert(id.clone());
                } else {
                    markers.remove(&id);
                }
                match model_path(record).filter(|model| {
                    Path::new(model)
                        .extension()
                        .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
                        && !model.contains("marker")
                }) {
                    Some(model) => {
                        let shown = spelt_name(record, read.header.is_localized);
                        models.insert(
                            id,
                            BaseModel {
                                model,
                                name: shown.or_else(|| editor_id(record)),
                                passable: NOT_IN_THE_WAY.contains(&record.signature),
                                bounds: box_is_solid(record.signature)
                                    .then(|| record.first(b"OBND").and_then(crate::objects::bounds))
                                    .flatten(),
                                kind: crate::objects::base_kind(record.signature),
                            },
                        );
                    }
                    None => {
                        models.remove(&id);
                    }
                }
            }
        },
    );
    (models, markers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_with_water_get_their_own_height_or_the_worlds() {
        let land = |x| CellLand {
            x,
            y: 0,
            heights: Vec::new(),
            colours: None,
            quarters: Vec::new(),
            water: None,
        };
        let mut cells: HashMap<(i32, i32), CellLand> = (0..4).map(|x| ((x, 0), land(x))).collect();
        let waters = Waters {
            world: Some(-14000.0),
            cells: HashMap::from([
                ((0, 0), (true, Some(12.0))),
                ((1, 0), (true, None)),
                ((2, 0), (false, Some(5.0))),
            ]),
        };
        waters.give(&mut cells);
        let at = |x: i32| cells.get(&(x, 0)).and_then(|cell| cell.water);
        // Its own height; the world's where it sets none; none where the
        // cell has no water, whatever height it names; none where the cell
        // says nothing.
        assert_eq!(at(0), Some(12.0));
        assert_eq!(at(1), Some(-14000.0));
        assert_eq!(at(2), None);
        assert_eq!(at(3), None);
    }

    #[test]
    fn plugins_build_on_their_masters_and_theirs_in_any_case() {
        let masters = HashMap::from([
            ("Skyrim.esm".to_owned(), Vec::new()),
            ("Town.esp".to_owned(), vec!["Skyrim.esm".to_owned()]),
            ("Town - Fix.esp".to_owned(), vec!["TOWN.esp".to_owned()]),
            ("A.esp".to_owned(), vec!["B.esp".to_owned()]),
            ("B.esp".to_owned(), vec!["A.esp".to_owned()]),
        ]);
        let ancestry = Ancestry::new(&masters);
        assert!(ancestry.builds_on("town - fix.esp", "skyrim.esm"));
        assert!(ancestry.builds_on("Town.esp", "Skyrim.esm"));
        assert!(!ancestry.builds_on("Town.esp", "Town - Fix.esp"));
        assert!(!ancestry.builds_on("Other.esp", "Skyrim.esm"));
        // Masters in a circle end.
        assert!(ancestry.builds_on("A.esp", "A.esp"));
    }

    fn land(fields: Vec<(&[u8; 4], Vec<u8>)>, flags: u32) -> Record {
        Record {
            signature: *b"LAND",
            form_id: 0x20,
            flags,
            subrecords: fields
                .into_iter()
                .map(|(signature, data)| plugin::Subrecord {
                    signature: *signature,
                    data,
                })
                .collect(),
            groups: Vec::new(),
        }
    }

    /// A flat height field at `offset` steps, with a rise of one step
    /// towards the north in each row.
    fn rising(offset: f32) -> Vec<u8> {
        let mut data = offset.to_le_bytes().to_vec();
        for _row in 0..33 {
            for column in 0..33 {
                data.push(u8::from(column == 0));
            }
        }
        data.extend([0; 3]);
        data
    }

    #[test]
    fn the_land_of_a_cell_keeps_every_point() {
        let colours = vec![7u8; 33 * 33 * 3];
        let cell = cell_land(
            &land(vec![(b"VHGT", rising(2.0)), (b"VCLR", colours.clone())], 0),
            (3, -2),
        )
        .unwrap();
        assert_eq!((cell.x, cell.y), (3, -2));
        assert_eq!(cell.heights.len(), 33 * 33);
        // The southern row: offset plus the first row's step, in units.
        assert_eq!(cell.heights[0], 3.0 * 8.0);
        assert_eq!(cell.heights[32], 3.0 * 8.0);
        // The northern row has risen one step per row.
        assert_eq!(cell.heights[32 * 33], 35.0 * 8.0);
        assert_eq!(cell.colours, Some(colours));
    }

    #[test]
    fn land_without_heights_or_deleted_is_none() {
        assert!(cell_land(&land(Vec::new(), 0), (0, 0)).is_none());
        assert!(cell_land(&land(vec![(b"VHGT", rising(0.0))], FLAG_DELETED), (0, 0)).is_none());
        // Colours cut short are left out, the heights stay.
        let short = land(vec![(b"VHGT", rising(0.0)), (b"VCLR", vec![1, 2, 3])], 0);
        assert_eq!(cell_land(&short, (0, 0)).unwrap().colours, None);
    }

    #[test]
    fn a_pass_is_taken_part_by_part_and_only_for_its_cells() {
        let mut reader = AreaReader::default();
        let cells = (0, 1, 0, 1);
        reader.last = Some(Pass {
            world: "Tamriel".to_owned(),
            cells,
            host: None,
            objects: Some(HashMap::new()),
            land: Some(Vec::new()),
            characters: Some(Vec::new()),
            ranks: HashMap::new(),
            off: HashSet::new(),
        });
        // Other cells or another world: read anew.
        assert!(
            reader
                .take("Tamriel", (0, 2, 0, 1), |pass| pass.land.take())
                .is_none()
        );
        assert!(
            reader
                .take("Sovngarde", cells, |pass| pass.land.take())
                .is_none()
        );
        assert!(
            reader
                .take("tamriel", cells, |pass| pass.land.take())
                .is_some()
        );
        // Each part only once; the pass is gone once all are taken.
        assert!(
            reader
                .take("Tamriel", cells, |pass| pass.land.take())
                .is_none()
        );
        assert!(
            reader
                .take("Tamriel", cells, |pass| pass.objects.take())
                .is_some()
        );
        assert!(reader.last.is_some());
        assert!(
            reader
                .take("Tamriel", cells, |pass| pass.characters.take())
                .is_some()
        );
        assert!(reader.last.is_none());
    }

    mod placed {
        use mallet_formats_bethesda::fixture::{self, RecordSpec};

        use super::*;

        fn world() -> RecordSpec {
            RecordSpec::new(*b"WRLD", 0x3C).with(*b"EDID", fixture::zstring("Tamriel"))
        }

        fn cell() -> RecordSpec {
            RecordSpec::new(*b"CELL", 0x200).with(*b"XCLC", fixture::cell_grid(1, 1))
        }

        /// An object in cell (1, 1), `step` units east of the cell's corner.
        fn placed(form_id: u32, step: f32) -> RecordSpec {
            fixture::reference(
                form_id,
                0x900,
                [4096.0 + step, 4200.0, 10.0],
                [0.0; 3],
                None,
            )
        }

        /// The object switched on and off with `parent`, the opposite way
        /// if `opposite`.
        fn child(form_id: u32, step: f32, parent: u32, opposite: bool) -> RecordSpec {
            let mut field = parent.to_le_bytes().to_vec();
            field.extend([u8::from(opposite), 0, 0, 0]);
            placed(form_id, step).with(*b"XESP", field)
        }

        fn plugin(masters: &[&str], placed: Vec<RecordSpec>) -> Vec<u8> {
            fixture::plugin_with_raw_groups(
                masters,
                0,
                &[fixture::worldspace(&world(), &[(cell(), placed)])],
            )
        }

        /// A farm the game starts without: a marker switched off by its own
        /// flag, a roof and a chimney on it switched on with it, and the
        /// ruin shown until the farm is built, switched the opposite way.
        fn game() -> Vec<u8> {
            let mut marker = placed(0x210, 0.0);
            marker.flags = FLAG_INITIALLY_DISABLED;
            plugin(
                &[],
                vec![
                    marker,
                    child(0x211, 10.0, 0x210, false),
                    child(0x212, 20.0, 0x210, true),
                    child(0x213, 30.0, 0x211, false),
                    // Its parent stands somewhere not read.
                    child(0x214, 40.0, 0x999, false),
                    placed(0x215, 50.0),
                ],
            )
        }

        fn reader(plugins: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, AreaReader) {
            let (folder, plugins) = crate::test_support::plugin_files(plugins);
            let reader = AreaReader {
                plugins,
                ..AreaReader::default()
            };
            (folder, reader)
        }

        /// The objects around the farm: their numbers and how far east.
        fn read(reader: &mut AreaReader) -> Vec<(u32, f32)> {
            reader
                .objects("Tamriel", [4200.0, 4200.0], 2048.0)
                .iter()
                .map(|object| (object.id.local_id, object.position[0] - 4096.0))
                .collect()
        }

        #[test]
        fn what_an_enable_parent_keeps_switched_off_is_left_out() {
            let (_folder, mut reader) = reader(&[("Skyrim.esm", game())]);
            assert_eq!(
                read(&mut reader),
                [(0x212, 20.0), (0x214, 40.0), (0x215, 50.0)]
            );
        }

        /// A character in the cell, with a base and a package.
        fn people() -> Vec<u8> {
            let mut sailor = placed(0x220, 5.0).with(*b"XLKR", {
                let mut field = 0x0000_0C00u32.to_le_bytes().to_vec();
                field.extend(0x215u32.to_le_bytes());
                field
            });
            sailor.signature = *b"ACHR";
            let mut gone = placed(0x221, 6.0);
            gone.signature = *b"ACHR";
            gone.flags = FLAG_INITIALLY_DISABLED;
            let base = RecordSpec::new(*b"NPC_", 0x900)
                .with(*b"EDID", fixture::zstring("DockWorker"))
                .with(*b"FULL", fixture::zstring("Dock Worker"))
                .with(*b"PKID", 0x901u32.to_le_bytes().to_vec());
            let package =
                RecordSpec::new(*b"PACK", 0x901).with(*b"EDID", fixture::zstring("SweepTheDock"));
            fixture::plugin_with_raw_groups(
                &[],
                0,
                &[
                    fixture::worldspace(
                        &world(),
                        &[(cell(), vec![placed(0x215, 50.0), sailor, gone])],
                    ),
                    fixture::group(*b"NPC_", 0, &fixture::record(&base)),
                    fixture::group(*b"PACK", 0, &fixture::record(&package)),
                ],
            )
        }

        #[test]
        fn placed_characters_are_read_with_who_they_are_and_what_they_do() {
            let (_folder, mut reader) = reader(&[("Skyrim.esm", people())]);
            let objects = reader.objects("Tamriel", [4200.0, 4200.0], 2048.0);
            // A character is no object of the area.
            assert_eq!(objects.len(), 1);
            let characters = reader.characters("Tamriel", [4200.0, 4200.0], 2048.0);
            // The one switched off is left out.
            assert_eq!(characters.len(), 1);
            let sailor = characters.first().unwrap();
            assert_eq!(sailor.object.id.local_id, 0x220);
            assert_eq!(sailor.object.links.len(), 1);
            assert_eq!(
                sailor.object.links.first().map(|link| link.local_id),
                Some(0x215)
            );
            let base = sailor.base.as_ref().unwrap();
            assert_eq!(base.editor_id.as_deref(), Some("DockWorker"));
            assert_eq!(base.name.as_deref(), Some("Dock Worker"));
            assert_eq!(base.package.as_deref(), Some("SweepTheDock"));
        }

        #[test]
        fn a_later_plugin_that_switches_the_parent_on_brings_its_children() {
            let restored = plugin(&["Skyrim.esm"], vec![placed(0x210, 0.0)]);
            let (_folder, mut reader) =
                reader(&[("Skyrim.esm", game()), ("Farm Restored.esp", restored)]);
            assert_eq!(
                read(&mut reader),
                [
                    (0x210, 0.0),
                    (0x211, 10.0),
                    (0x213, 30.0),
                    (0x214, 40.0),
                    (0x215, 50.0)
                ]
            );
        }

        #[test]
        fn mod_mallets_own_moves_are_not_read_as_where_objects_stand() {
            let moved = plugin(&["Skyrim.esm"], vec![placed(0x215, 1500.0)]);
            let other = plugin(&["Skyrim.esm"], vec![placed(0x214, 45.0)]);
            let (_folder, mut reader) = reader(&[
                ("Skyrim.esm", game()),
                ("Town.esp", other),
                ("Mod Mallet Patch 2 - Mod Mallet Moves.esp", moved),
            ]);
            assert_eq!(
                read(&mut reader),
                [(0x212, 20.0), (0x214, 45.0), (0x215, 50.0)]
            );
        }

        #[test]
        fn objects_of_the_game_a_mod_swapped_or_moved_say_how_the_game_has_them() {
            // One mod makes the game's barn another building where it
            // stands and moves another one 1500 units; a third it only
            // nudges.
            let swapped =
                fixture::reference(0x215, 0x0100_0901, [4146.0, 4200.0, 10.0], [0.0; 3], None);
            let changes = plugin(
                &["Skyrim.esm"],
                vec![swapped, placed(0x214, 1540.0), placed(0x212, 25.0)],
            );
            let (_folder, mut reader) = reader(&[("Skyrim.esm", game()), ("Wooden.esp", changes)]);
            let objects = reader.objects("Tamriel", [4200.0, 4200.0], 2048.0);
            let game_of = |local_id: u32| {
                objects
                    .iter()
                    .find(|object| object.id.local_id == local_id)
                    .and_then(|object| object.game.clone())
            };

            let barn = game_of(0x215).unwrap();
            assert_eq!(barn.base, Some(RecordId::new("skyrim.esm", 0x900)));
            assert!(!barn.moved);
            let moved = game_of(0x214).unwrap();
            assert_eq!(moved.base, None);
            assert!(moved.moved);
            assert_eq!(moved.position, [4136.0, 4200.0, 10.0]);
            assert_eq!(game_of(0x212), None);
        }

        #[test]
        fn a_child_of_an_unread_parent_is_drawn_either_way() {
            let mut switches = Switches::default();
            let record = |opposite: bool| {
                let mut field = 0x0000_0C00u32.to_le_bytes().to_vec();
                field.extend(u32::from(opposite).to_le_bytes());
                Record {
                    signature: *b"REFR",
                    form_id: 0,
                    flags: 0,
                    subrecords: vec![plugin::Subrecord {
                        signature: *b"XESP",
                        data: field,
                    }],
                    groups: Vec::new(),
                }
            };
            let same = RecordId::new("a.esp", 1);
            let opposite = RecordId::new("a.esp", 2);
            switches.note(&record(false), &[], "a.esp", &same);
            switches.note(&record(true), &[], "a.esp", &opposite);
            assert!(switches.starts_on(&same));
            assert!(switches.starts_on(&opposite));
        }

        #[test]
        fn a_circle_of_parents_counts_as_switched_on() {
            let mut switches = Switches::default();
            let parent = |id: u32| {
                let mut field = id.to_le_bytes().to_vec();
                field.extend([0; 4]);
                Record {
                    signature: *b"REFR",
                    form_id: 0,
                    flags: 0,
                    subrecords: vec![plugin::Subrecord {
                        signature: *b"XESP",
                        data: field,
                    }],
                    groups: Vec::new(),
                }
            };
            let a = RecordId::new("a.esp", 1);
            let b = RecordId::new("a.esp", 2);
            switches.note(&parent(2), &[], "a.esp", &a);
            switches.note(&parent(1), &[], "a.esp", &b);
            assert!(switches.starts_on(&a));
        }

        /// A worldspace named `name` on the land of `Tamriel`.
        fn on_tamriels_land(form_id: u32, name: &str) -> RecordSpec {
            RecordSpec::new(*b"WRLD", form_id)
                .with(*b"EDID", fixture::zstring(name))
                .with(*b"WNAM", 0x3Cu32.to_le_bytes().to_vec())
                .with(*b"PNAM", vec![0x01, 0x00])
        }

        /// The cell at (`x`, `y`) of a world.
        fn cell_at(form_id: u32, x: i32, y: i32) -> RecordSpec {
            RecordSpec::new(*b"CELL", form_id).with(*b"XCLC", fixture::cell_grid(x, y))
        }

        fn object(form_id: u32, base: u32, x: f32, y: f32) -> RecordSpec {
            fixture::reference(form_id, base, [x, y, 0.0], [0.0; 3], None)
        }

        /// A walled town on Tamriel's land, as the game has its cities:
        /// Tamriel keeps a reduced house, a reduced piece of ground and a
        /// copy of the wall where the town stands, so that it is seen from
        /// outside; a world made for a scene of a quest copies the house
        /// once more.
        fn walled_town() -> Vec<u8> {
            let model = |form_id: u32, path: &str| {
                fixture::record(
                    &RecordSpec::new(*b"STAT", form_id).with(*b"MODL", fixture::zstring(path)),
                )
            };
            let bases = [
                model(0x901, "architecture\\town\\house01.nif"),
                model(0x902, "architecture\\town\\house01lod.nif"),
                model(0x903, "architecture\\town\\wall01.nif"),
                model(0x904, "architecture\\town\\streetslod02.nif"),
                model(0x905, "landscape\\rock01.nif"),
            ]
            .concat();
            fixture::plugin_with_raw_groups(
                &[],
                0,
                &[
                    fixture::group(*b"STAT", 0, &bases),
                    fixture::worldspace(
                        &world(),
                        &[
                            (
                                cell(),
                                vec![
                                    object(0x210, 0x902, 4300.0, 4300.0),
                                    object(0x211, 0x903, 4500.0, 4300.0),
                                    object(0x212, 0x904, 4400.0, 4400.0),
                                    object(0x213, 0x905, 5000.0, 5000.0),
                                ],
                            ),
                            // Far from the town, a reduced model stays.
                            (
                                cell_at(0x201, 0, 0),
                                vec![object(0x214, 0x902, 3000.0, 3000.0)],
                            ),
                        ],
                    ),
                    fixture::worldspace(
                        &on_tamriels_land(0x50, "TownWorld"),
                        &[(
                            cell_at(0x300, 1, 1),
                            vec![
                                object(0x310, 0x901, 4300.0, 4300.0),
                                object(0x311, 0x903, 4504.0, 4300.0),
                                object(0x312, 0x905, 6000.0, 4500.0),
                            ],
                        )],
                    ),
                    fixture::worldspace(
                        &on_tamriels_land(0x60, "TownSceneWorld"),
                        &[(
                            cell_at(0x400, 1, 1),
                            vec![object(0x410, 0x901, 4302.0, 4300.0)],
                        )],
                    ),
                ],
            )
        }

        #[test]
        fn a_city_on_its_hosts_land_is_drawn_once_without_the_hosts_stand_ins() {
            let (_folder, mut reader) = reader(&[("Skyrim.esm", walled_town())]);
            let objects = reader.objects("Tamriel", [4200.0, 4200.0], 4096.0);
            let drawn: Vec<(u32, u32)> = objects
                .iter()
                .map(|object| (object.id.local_id, object.world.as_ref().unwrap().local_id))
                .collect();
            assert_eq!(
                drawn,
                [
                    (0x213, 0x3C),
                    (0x214, 0x3C),
                    (0x310, 0x50),
                    (0x311, 0x50),
                    (0x312, 0x50)
                ]
            );
        }

        #[test]
        fn reduced_models_are_known_by_their_names() {
            for reduced in [
                "meshes/architecture/whiterun/wrbuildings/wrbreezehome01lod.nif",
                "meshes/architecture/windhelm/whinnlandlod02.nif",
                "meshes\\architecture\\whiterun\\wrbuildings\\WRLODWindowGlow01.NIF",
                "meshes/architecture/markarth/mrkcastlelod.nif",
            ] {
                assert!(is_reduced_model(reduced), "{reduced}");
            }
            for full in [
                "meshes/architecture/whiterun/wrbuildings/wrbreezehome01.nif",
                "meshes/clutter/flood01.nif",
                "meshes/architecture/lodge/lodgewall01.nif",
                "",
            ] {
                assert!(!is_reduced_model(full), "{full}");
            }
        }
    }

    proptest::proptest! {
        #[test]
        fn land_never_panics_on_arbitrary_fields(
            vhgt in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..1200),
            vclr in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..3400),
            flags in proptest::prelude::any::<u32>(),
        ) {
            let _ = cell_land(&land(vec![(b"VHGT", vhgt), (b"VCLR", vclr)], flags), (0, 0));
        }

        #[test]
        fn placed_objects_never_panic_on_arbitrary_fields(
            name in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..8),
            data in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..32),
            xesp in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..12),
            xlkr in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..16),
            flags in proptest::prelude::any::<u32>(),
        ) {
            let field = |signature: &[u8; 4], data: Vec<u8>| plugin::Subrecord {
                signature: *signature,
                data,
            };
            let record = Record {
                signature: *b"REFR",
                form_id: 0x0100_0800,
                flags,
                subrecords: vec![
                    field(b"NAME", name),
                    field(b"DATA", data),
                    field(b"XESP", xesp),
                    field(b"XLKR", xlkr),
                ],
                groups: Vec::new(),
            };
            let masters = ["Skyrim.esm".to_owned()];
            let id = RecordId::new("mod.esp", 0x800);
            let _ = area_object(&record, &masters, "Mod.esp", id.clone());
            let _ = links_of(&record, &masters, "Mod.esp");
            let mut switches = Switches::default();
            switches.note(&record, &masters, "Mod.esp", &id);
            let _ = switches.starts_on(&id);
        }
    }
}

#[cfg(test)]
mod copies_of_a_city {
    use super::*;

    fn object(world: u32, local_id: u32, x: f32) -> AreaObject {
        AreaObject {
            id: RecordId::new("skyrim.esm", local_id),
            plugin: "Skyrim.esm".to_owned(),
            base: RecordId::new("skyrim.esm", 0x100),
            position: [x, 10.0, 0.0],
            rotation: [0.0; 3],
            scale: 1.0,
            anchored: false,
            world: Some(RecordId::new("skyrim.esm", world)),
            game: None,
            links: Vec::new(),
        }
    }

    #[test]
    fn the_city_is_kept_where_a_scene_world_places_more_around() {
        let (host, city, scene) = (0x3C, 0x1691D, 0xD45F0);
        // Here the scene's copy places three objects, the city one.
        let placed = vec![
            object(city, 0x1, 0.0),
            object(scene, 0x2, 0.0),
            object(scene, 0x3, 900.0),
            object(scene, 0x4, 1800.0),
        ];
        let rank = |world: &RecordId| match world.local_id {
            0x1691D => WorldRank {
                scene: false,
                smaller: -1131,
            },
            0xD45F0 => WorldRank {
                scene: true,
                smaller: -518,
            },
            _ => WorldRank::default(),
        };
        let kept = leave_out_stand_ins(
            placed,
            &RecordId::new("skyrim.esm", host),
            |_| Some("windhelm/house01.nif"),
            rank,
        );
        let ids: Vec<u32> = kept.iter().map(|object| object.id.local_id).collect();
        assert_eq!(ids, vec![0x1, 0x3, 0x4]);
    }
}
