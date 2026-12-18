//! The navigation meshes and the ground in chosen cells, every plugin's
//! version, for telling whether hidden objects carry paths (ADR 0051).
//!
//! Outside, only the blocks of cells that hold a chosen cell are entered;
//! inside, only the children of the chosen cells. A worldspace that stands
//! on the land of a chosen one, such as a city in its walls, counts as
//! chosen with the same cells. Nothing is written.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{
    Beyond, GroundCell, NavmeshShape, NearHidden, PlacedAnchor, PlacedDestination,
};
use mallet_core::facts::objects::Place;
use mallet_core::grid::{self, whole};
use mallet_formats_bethesda::navmesh;
use mallet_formats_bethesda::plugin::{self, GroupLabel, Plugin, Record, group_type};

use crate::cells::{self, CHILDREN, cell_position, holds_any, land_parent, read_where, world_of};
use crate::cut_anchors;
use crate::destinations::{self, Collector};
use crate::game::Game;
use crate::ingest;
use crate::navmeshes::NAVMESH;
use crate::records::{FLAG_DELETED, editor_id, record_id};
use crate::terrain;

/// The flat groups read for the places characters walk to, and for what no
/// cut may come close to (activators, markers).
const FLAT_ANCHORED: [plugin::Signature; 6] =
    [*b"DOOR", *b"FURN", *b"IDLM", *b"ACTI", *b"TACT", *b"STAT"];

/// The records read inside a worldspace.
const OUTSIDE: [plugin::Signature; 5] = [*b"WRLD", *b"CELL", NAVMESH, *b"LAND", *b"REFR"];

/// The records read for the ground alone.
const GROUND: [plugin::Signature; 3] = [*b"WRLD", *b"CELL", *b"LAND"];

/// As [`OUTSIDE`], and the placed characters.
const OUTSIDE_ANCHORED: [plugin::Signature; 6] =
    [*b"WRLD", *b"CELL", NAVMESH, *b"LAND", *b"REFR", *b"ACHR"];

/// The cells to read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Around {
    /// Outside: by the internal name of the worldspace (any case), its
    /// cells as column and row.
    pub worlds: BTreeMap<String, BTreeSet<(i32, i32)>>,
    /// Inside: the cells.
    pub interiors: BTreeSet<RecordId>,
}

/// Reads the chosen interior
impl Around {
    /// Whether no cell is chosen.
    pub fn is_empty(&self) -> bool {
        self.worlds.values().all(BTreeSet::is_empty) && self.interiors.is_empty()
    }
}

/// The navigation meshes and the ground of the cells `around` in the
/// setup of `game` in `game_dir`; `local_dir` holds `plugins.txt`, as for
/// [`ingest::read_setup`].
pub fn read(game: Game, game_dir: &Path, local_dir: Option<&Path>, around: &Around) -> NearHidden {
    let plugins = ingest::active_plugin_files(game, game_dir, local_dir);
    read_plugins(&plugins, around)
}

/// The navigation meshes, the ground and the places characters walk to in
/// the cells `around`, as [`read_with_destinations`], every version but
/// that of Mod Mallet's plugins of paths (ADR 0070): the setup as the mods
/// make it, to tell what they do to each other (ADR 0097).
pub fn read_without_paths_with_destinations(
    game: Game,
    game_dir: &Path,
    local_dir: Option<&Path>,
    around: &Around,
) -> (NearHidden, Vec<PlacedDestination>) {
    let plugins: Vec<(String, PathBuf)> = ingest::active_plugin_files(game, game_dir, local_dir)
        .into_iter()
        .filter(|(name, _)| !crate::swap::is_paths_plugin(name))
        .collect();
    read_plugins_with_destinations(&plugins, around)
}

/// The navigation meshes and the ground of the cells `around` in
/// `plugins`, the active plugins in load order by name and file.
pub fn read_plugins(plugins: &[(String, PathBuf)], around: &Around) -> NearHidden {
    read_plugins_with_destinations(plugins, around).0
}

/// The navigation meshes and the ground of the cells `around` in the
/// setup of `game` in `game_dir`, as [`read`], and the places characters
/// walk to there (ADR 0059).
pub fn read_with_destinations(
    game: Game,
    game_dir: &Path,
    local_dir: Option<&Path>,
    around: &Around,
) -> (NearHidden, Vec<PlacedDestination>) {
    let plugins = ingest::active_plugin_files(game, game_dir, local_dir);
    read_plugins_with_destinations(&plugins, around)
}

/// The navigation meshes and the ground of the cells `around` in
/// `plugins`, as [`read_plugins`], and the places characters walk to
/// there: doors, furniture, idle markers and map markers (ADR 0059).
pub fn read_plugins_with_destinations(
    plugins: &[(String, PathBuf)],
    around: &Around,
) -> (NearHidden, Vec<PlacedDestination>) {
    let (near, destinations, _) = read_plugins_swimming(plugins, around);
    (near, destinations)
}

/// The triangles of each navigation mesh that lie in water, as the plugins
/// flag them: characters swim there. One set per mesh of
/// [`NearHidden::navmeshes`], by the same number.
pub type Swimming = Vec<BTreeSet<u32>>;

/// As [`read_plugins_with_destinations`], and which triangles of each mesh
/// are flagged as water (a mesh's own flag, never a guess from the height of
/// the water around).
pub fn read_plugins_swimming(
    plugins: &[(String, PathBuf)],
    around: &Around,
) -> (NearHidden, Vec<PlacedDestination>, Swimming) {
    let (near, destinations, _, swimming) = read_found(plugins, around, false);
    (near, destinations, swimming)
}

/// As [`read_plugins_with_destinations`], and the things no cut of the paths
/// may come close to: placed activators, where placed characters start and
/// markers ([`PlacedAnchor`]). Reading them takes the base objects and the
/// placed characters of the chosen cells too, so the plain readers do not.
pub fn read_plugins_anchored(
    plugins: &[(String, PathBuf)],
    around: &Around,
) -> (NearHidden, Vec<PlacedDestination>, Vec<PlacedAnchor>) {
    let (near, destinations, anchors, _) = read_found(plugins, around, true);
    (near, destinations, anchors)
}

/// One reading of the plugins: the cells it asks for, and what it found.
struct Job<'a> {
    /// The cells to read.
    around: &'a Around,
    /// Whether Mod Mallet's plugins of paths are read too.
    paths_plugins: bool,
    /// What was found so far.
    found: Found,
}

impl Job<'_> {
    /// Whether this reading looks into the plugin `name`.
    fn reads(&self, name: &str) -> bool {
        self.paths_plugins || !crate::swap::is_paths_plugin(name)
    }

    /// Whether it asks for outside cells.
    fn wants_outside(&self) -> bool {
        self.around.worlds.values().any(|cells| !cells.is_empty())
    }

    /// Whether it asks for interior cells.
    fn wants_inside(&self) -> bool {
        !self.around.interiors.is_empty()
    }
}

/// One of several readings made in one pass over the plugins
/// ([`read_each_with_destinations`]).
#[derive(Debug, Clone, Copy)]
pub struct Reading<'a> {
    /// The cells to read.
    pub around: &'a Around,
    /// Whether Mod Mallet's plugins of paths are read too.
    pub paths_plugins: bool,
}

/// The navigation meshes, the ground and the places characters walk to for
/// each of `readings`, as [`read_with_destinations`] (with Mod Mallet's
/// plugins of paths) or [`read_without_paths_with_destinations`] (without)
/// returns them for its cells, in the order of `readings`, but with every
/// plugin read once for all of them: what each reading finds does not
/// depend on the others.
pub fn read_each_with_destinations(
    game: Game,
    game_dir: &Path,
    local_dir: Option<&Path>,
    readings: &[Reading<'_>],
) -> Vec<(NearHidden, Vec<PlacedDestination>)> {
    let plugins = ingest::active_plugin_files(game, game_dir, local_dir);
    read_batch(&plugins, readings)
}

/// As [`read_each_with_destinations`] for the active `plugins`.
fn read_batch(
    plugins: &[(String, PathBuf)],
    readings: &[Reading<'_>],
) -> Vec<(NearHidden, Vec<PlacedDestination>)> {
    let mut jobs: Vec<Job<'_>> = readings
        .iter()
        .map(|reading| Job {
            around: reading.around,
            paths_plugins: reading.paths_plugins,
            found: Found::default(),
        })
        .collect();
    read_jobs(plugins, &mut jobs);
    jobs.into_iter()
        .map(|job| {
            let (near, destinations, _, _) = finish(job.found);
            (near, destinations)
        })
        .collect()
}

/// The ground of the cells `around` in `plugins`, in the version the last of
/// them has, and nothing else: a pass that takes in the worldspaces, the
/// cells and their land only, which is far cheaper than reading the meshes
/// and the placed objects as well. The same ground as
/// [`read_plugins`] returns in [`NearHidden::ground`].
pub fn read_plugins_ground(plugins: &[(String, PathBuf)], around: &Around) -> Vec<GroundCell> {
    let mut jobs = [Job {
        around,
        paths_plugins: true,
        found: Found::default(),
    }];
    if jobs.iter().any(Job::wants_outside) {
        outside_with(plugins, &mut jobs, true);
    }
    let [job] = jobs;
    job.found.finish_swimming().0.ground
}

/// The shared reading: with `anchored`, the anchors too.
fn read_found(
    plugins: &[(String, PathBuf)],
    around: &Around,
    anchored: bool,
) -> (
    NearHidden,
    Vec<PlacedDestination>,
    Vec<PlacedAnchor>,
    Swimming,
) {
    let mut jobs = [Job {
        around,
        paths_plugins: true,
        found: Found {
            anchors: anchored.then(cut_anchors::Collector::default),
            ..Found::default()
        },
    }];
    read_jobs(plugins, &mut jobs);
    let [job] = jobs;
    finish(job.found)
}

/// Reads the plugins for every job, each plugin once for all.
fn read_jobs(plugins: &[(String, PathBuf)], jobs: &mut [Job<'_>]) {
    if jobs.iter().any(Job::wants_outside) {
        outside(plugins, jobs);
    }
    if jobs.iter().any(Job::wants_inside) {
        inside(plugins, jobs);
    }
}

/// What a reading found, once all plugins were read.
fn finish(
    mut found: Found,
) -> (
    NearHidden,
    Vec<PlacedDestination>,
    Vec<PlacedAnchor>,
    Swimming,
) {
    let destinations = std::mem::take(&mut found.destinations).finish();
    let anchors = found
        .anchors
        .take()
        .map_or_default(cut_anchors::Collector::finish);
    let (near, swimming) = found.finish_swimming();
    (near, destinations, anchors, swimming)
}

/// What the passes found, before the version the game uses is known.
#[derive(Default)]
struct Found {
    /// Every version of every navigation mesh, in load order; `None` for a
    /// version that deletes it or whose geometry cannot be read.
    versions: Vec<(RecordId, Option<NavmeshShape>)>,
    /// For each of [`Self::versions`], its triangles flagged as water.
    swimming: Vec<BTreeSet<u32>>,
    /// The ground by worldspace and cell, the last version.
    ground: HashMap<(RecordId, i32, i32), Option<Vec<i32>>>,
    /// The chosen worldspaces that stand on another one's land, and that
    /// one.
    land_of: HashMap<RecordId, RecordId>,
    /// The cells chosen in each worldspace read.
    cells: HashMap<RecordId, BTreeSet<(i32, i32)>>,
    /// The places characters walk to (ADR 0059).
    destinations: Collector,
    /// The things no cut may come close to, where they are asked for.
    anchors: Option<cut_anchors::Collector>,
    /// By worldspace and cell, whether the cell has water and the height
    /// it sets, the last version.
    cell_water: HashMap<(RecordId, i32, i32), (bool, Option<f32>)>,
    /// The height of each worldspace's water where cells set none.
    world_water: HashMap<RecordId, f32>,
}

impl Found {
    /// Takes in one plugin's version of a mesh.
    fn push_version(
        &mut self,
        (id, shape, swimming): (RecordId, Option<NavmeshShape>, BTreeSet<u32>),
    ) {
        self.versions.push((id, shape));
        self.swimming.push(swimming);
    }

    fn finish_swimming(self) -> (NearHidden, Swimming) {
        let last: HashMap<&RecordId, usize> = self
            .versions
            .iter()
            .enumerate()
            .map(|(index, (id, _))| (id, index))
            .collect();
        let (navmeshes, swimming): (Vec<NavmeshShape>, Swimming) = self
            .versions
            .iter()
            .zip(&self.swimming)
            .enumerate()
            .filter_map(|(index, ((id, shape), swimming))| {
                let mut shape = shape.clone()?;
                shape.used = last.get(id) == Some(&index);
                Some((shape, swimming.clone()))
            })
            .unzip();

        let own: BTreeMap<(RecordId, i32, i32), Vec<i32>> = self
            .ground
            .into_iter()
            .filter_map(|(key, heights)| Some((key, heights?)))
            .collect();
        let water = |world: &RecordId, x: i32, y: i32| -> Option<i32> {
            let (has_water, own) = self.cell_water.get(&(world.clone(), x, y))?;
            let default = self.world_water.get(world).copied().or_else(|| {
                let parent = self.land_of.get(world)?;
                self.world_water.get(parent).copied()
            });
            has_water.then(|| own.or(default)).flatten().map(whole)
        };
        let mut ground: Vec<GroundCell> = Vec::new();
        for ((world, x, y), heights) in &own {
            ground.push(GroundCell {
                worldspace: world.clone(),
                x: *x,
                y: *y,
                heights: heights.clone(),
                water: water(world, *x, *y),
            });
        }
        // A city stands on the land of the worldspace around it.
        for (child, parent) in &self.land_of {
            for &(x, y) in self.cells.get(child).into_iter().flatten() {
                if own.contains_key(&(child.clone(), x, y)) {
                    continue;
                }
                if let Some(heights) = own.get(&(parent.clone(), x, y)) {
                    ground.push(GroundCell {
                        worldspace: child.clone(),
                        x,
                        y,
                        heights: heights.clone(),
                        water: water(child, x, y).or_else(|| water(parent, x, y)),
                    });
                }
            }
        }
        ground.sort_by(|a, b| (&a.worldspace, a.x, a.y).cmp(&(&b.worldspace, b.x, b.y)));
        (NearHidden { navmeshes, ground }, swimming)
    }
}

/// What one reading keeps while it goes through the plugins' outside
/// cells.
struct Outside {
    /// Every cell it asks for.
    all_cells: BTreeSet<(i32, i32)>,
    /// The cells by the name of the worldspace (lower case).
    wanted_names: HashMap<String, BTreeSet<(i32, i32)>>,
    /// The worldspaces read, with their names for people.
    worlds: HashMap<RecordId, String>,
    /// Whether the groups that were read are exactly those this reading
    /// enters.
    exact: bool,
}

impl Outside {
    /// The state of a reading of `around`.
    fn new(around: &Around) -> Self {
        Self {
            all_cells: around.worlds.values().flatten().copied().collect(),
            wanted_names: around
                .worlds
                .iter()
                .map(|(name, cells)| (name.to_lowercase(), cells.clone()))
                .collect(),
            worlds: HashMap::new(),
            exact: false,
        }
    }

    /// Takes in what the plugin `name` says of the chosen cells. `read`
    /// may hold more than this reading asked for: records in blocks it
    /// would not have entered are left out.
    #[allow(clippy::too_many_lines)]
    fn take(&mut self, found: &mut Found, name: &str, read: &Plugin) {
        let masters = &read.header.masters;
        let localized = read.header.is_localized;
        // This plugin's versions of the chosen cells: where they lie.
        let mut cells: HashMap<RecordId, (RecordId, (i32, i32))> = HashMap::new();
        let mut world_ids: HashMap<u32, RecordId> = HashMap::new();
        for record in &read.records {
            if !self.exact
                && !record
                    .groups
                    .iter()
                    .all(|group| holds_any(*group, &self.all_cells))
            {
                continue;
            }
            match &record.signature {
                b"WRLD" => {
                    let id = record_id(record.form_id, masters, name);
                    if let Some(water) = terrain::world_water(record) {
                        found.world_water.insert(id.clone(), water);
                    }
                    if self.worlds.contains_key(&id) {
                        continue;
                    }
                    let own_name = editor_id(record);
                    if let Some(chosen) = own_name
                        .as_ref()
                        .and_then(|own| self.wanted_names.get(&own.to_lowercase()))
                    {
                        found.cells.insert(id.clone(), chosen.clone());
                    } else if let Some(parent) = land_parent(record, masters, name)
                        && let Some(chosen) = found.cells.get(&parent).cloned()
                    {
                        found.cells.insert(id.clone(), chosen);
                        found.land_of.insert(id.clone(), parent);
                    } else {
                        continue;
                    }
                    self.worlds.insert(id, own_name.unwrap_or_default());
                }
                b"CELL" => {
                    let Some(world) = world_of(record, masters, name) else {
                        continue;
                    };
                    let Some(position) = cell_position(record) else {
                        continue;
                    };
                    if found
                        .cells
                        .get(&world)
                        .is_some_and(|chosen| chosen.contains(&position))
                    {
                        found.cell_water.insert(
                            (world.clone(), position.0, position.1),
                            terrain::cell_water(record),
                        );
                        cells.insert(record_id(record.form_id, masters, name), (world, position));
                    }
                }
                b"LAND" => {
                    let Some((world, (x, y))) = cell_of(record, masters, name, &cells) else {
                        continue;
                    };
                    let heights = (record.flags & FLAG_DELETED == 0)
                        .then(|| record.first(b"VHGT").and_then(terrain::height_grid))
                        .flatten()
                        .map(|heights| heights.into_iter().map(whole).collect());
                    found.ground.insert((world.clone(), *x, *y), heights);
                }
                _ if record.signature == NAVMESH => {
                    let Some((world, (x, y))) = cell_of(record, masters, name, &cells) else {
                        continue;
                    };
                    let place_name = self
                        .worlds
                        .get(world)
                        .map(|world_name| format!("{world_name} {x},{y}"));
                    let place = Place::Exterior {
                        worldspace: world.clone(),
                    };
                    found.push_version(version(record, masters, name, place, place_name));
                }
                b"REFR" => {
                    placed_outside(found, record, masters, name, localized, &mut world_ids);
                }
                b"ACHR" => placed_anchor_outside(found, record, masters, name),
                signature if cut_anchors::BASES.contains(signature) => {
                    if let Some(anchors) = &mut found.anchors {
                        anchors.base(record, masters, name);
                    }
                }
                signature if destinations::BASES.contains(signature) => {
                    found.destinations.base(record, masters, name, localized);
                    // The anchors want to know the doors too: what they link to.
                    if signature == b"DOOR"
                        && let Some(anchors) = &mut found.anchors
                    {
                        anchors.base(record, masters, name);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Lets every reading in `jobs` that asks for cells and looks into the plugin
/// `name` take in what the plugin says, with its state in `states`. The
/// readings do not depend on each other, so a plugin with many records is
/// taken in by all of them at the same time.
fn each_job<S: Send>(
    jobs: &mut [Job<'_>],
    states: &mut [Option<S>],
    name: &str,
    many_records: bool,
    work: &(dyn Fn(&mut Job<'_>, &mut S) + Sync),
) {
    let mut active: Vec<(&mut Job<'_>, &mut S)> = jobs
        .iter_mut()
        .zip(states.iter_mut())
        .filter_map(|(job, state)| {
            let state = state.as_mut()?;
            job.reads(name).then_some((job, state))
        })
        .collect();
    if !many_records || active.len() < 2 {
        for (job, state) in active {
            work(job, state);
        }
        return;
    }
    let first = active.pop();
    std::thread::scope(|scope| {
        for (job, state) in active {
            scope.spawn(move || work(job, state));
        }
        if let Some((job, state)) = first {
            work(job, state);
        }
    });
}

/// A plugin with this many records is taken in by the readings in parallel:
/// below, starting threads costs more than it saves.
#[cfg(not(test))]
const MANY_RECORDS: usize = 2000;

/// In tests every plugin is taken in in parallel, to test that.
#[cfg(test)]
const MANY_RECORDS: usize = 1;

/// Reads the chosen outside cells of every plugin, for every job that asks
/// for some: a plugin is read once, for the cells of all of them.
fn outside(plugins: &[(String, PathBuf)], jobs: &mut [Job<'_>]) {
    outside_with(plugins, jobs, false);
}

/// As [`outside`]; with `ground_only`, only the worldspaces, the cells and
/// the land are read.
fn outside_with(plugins: &[(String, PathBuf)], jobs: &mut [Job<'_>], ground_only: bool) {
    let mut states: Vec<Option<Outside>> = jobs
        .iter()
        .map(|job| job.wants_outside().then(|| Outside::new(job.around)))
        .collect();
    let all_cells: BTreeSet<(i32, i32)> = states
        .iter()
        .flatten()
        .flat_map(|state| state.all_cells.iter().copied())
        .collect();
    for state in states.iter_mut().flatten() {
        state.exact = state.all_cells == all_cells;
    }
    let descend = |group: GroupLabel| holds_any(group, &all_cells);
    let anchored = jobs.iter().any(|job| job.found.anchors.is_some());
    let request = plugin::Request {
        flat: if ground_only {
            &[]
        } else if anchored {
            &FLAT_ANCHORED
        } else {
            &destinations::BASES
        },
        nested: &[*b"WRLD"],
        nested_records: if ground_only {
            &GROUND
        } else if anchored {
            &OUTSIDE_ANCHORED
        } else {
            &OUTSIDE
        },
        nested_overrides: &[],
    };
    // Which plugins any job looks into.
    let wanted: Vec<bool> = plugins
        .iter()
        .map(|(name, _)| {
            jobs.iter()
                .zip(&states)
                .any(|(job, state)| state.is_some() && job.reads(name))
        })
        .collect();
    let read = |index: usize| -> Option<Plugin> {
        if !*wanted.get(index)? {
            return None;
        }
        let (_, path) = plugins.get(index)?;
        read_where(path, &request, &descend)
    };
    cells::read_ordered(plugins.len(), &read, &mut |index, read: Option<Plugin>| {
        let (Some(read), Some((name, _))) = (read, plugins.get(index)) else {
            return;
        };
        let many = read.records.len() >= MANY_RECORDS;
        each_job(jobs, &mut states, name, many, &|job, state| {
            state.take(&mut job.found, name, &read);
        });
    });
}

/// Takes in a placed object outside, if it stands in a chosen cell. Placed
/// objects are kept by where they stand: those the game keeps loaded lie
/// in a cell of their own.
fn placed_outside(
    found: &mut Found,
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    localized: bool,
    world_ids: &mut HashMap<u32, RecordId>,
) {
    let Some(label) = record
        .groups
        .iter()
        .find(|group| group.group_type == group_type::WORLD_CHILDREN)
        .map(|group| group.label)
    else {
        return;
    };
    // Most placed objects stand in worlds nobody asked for: the name of the
    // world is made once per plugin.
    let world = world_ids
        .entry(label)
        .or_insert_with(|| record_id(label, masters, plugin_name));
    let Some(chosen) = found.cells.get(&*world) else {
        return;
    };
    let place = || Place::Exterior {
        worldspace: world.clone(),
    };
    if let Some(anchors) = &mut found.anchors {
        anchors.placed(record, masters, plugin_name, place(), |[x, y, _]| {
            chosen.contains(&(grid::cell_of(x), grid::cell_of(y)))
        });
    }
    found.destinations.placed(
        record,
        masters,
        plugin_name,
        localized,
        place,
        |[x, y, _]| chosen.contains(&(grid::cell_of(x), grid::cell_of(y))),
    );
}

/// Takes in a placed character outside as an anchor, if it stands in a
/// chosen cell: the position it starts at.
fn placed_anchor_outside(
    found: &mut Found,
    record: &Record,
    masters: &[String],
    plugin_name: &str,
) {
    let Some(world) = world_of(record, masters, plugin_name) else {
        return;
    };
    let Some(chosen) = found.cells.get(&world) else {
        return;
    };
    let place = Place::Exterior { worldspace: world };
    if let Some(anchors) = &mut found.anchors {
        anchors.placed(record, masters, plugin_name, place, |[x, y, _]| {
            chosen.contains(&(grid::cell_of(x), grid::cell_of(y)))
        });
    }
}

/// What one reading keeps while it goes through the plugins' interior
/// cells.
struct Inside {
    /// The local numbers of the cells it asks for.
    numbers: BTreeSet<u32>,
    /// The names of the cells, by cell.
    names: HashMap<RecordId, String>,
    /// Whether the groups that were read are exactly those this reading
    /// enters.
    exact: bool,
}

impl Inside {
    /// Whether a group may hold children of a cell this reading asks for.
    /// A plugin labels a cell's children by its form ID as it writes it,
    /// which depends on its masters: the number within the plugin decides
    /// which children are entered, the masters which are kept.
    fn enters(&self, group: GroupLabel) -> bool {
        !CHILDREN.contains(&group.group_type) || self.numbers.contains(&(group.label & 0x00FF_FFFF))
    }

    /// Takes in what the plugin `name` says of the chosen cells. `read` may
    /// hold more than this reading asked for: records in groups it would
    /// not have entered are left out.
    fn take(&mut self, found: &mut Found, around: &Around, name: &str, read: &Plugin) {
        let masters = &read.header.masters;
        let localized = read.header.is_localized;
        for record in &read.records {
            if !self.exact && !record.groups.iter().all(|group| self.enters(*group)) {
                continue;
            }
            if destinations::BASES.contains(&record.signature) {
                found.destinations.base(record, masters, name, localized);
                if &record.signature == b"DOOR"
                    && let Some(anchors) = &mut found.anchors
                {
                    anchors.base(record, masters, name);
                }
                continue;
            }
            if cut_anchors::BASES.contains(&record.signature) {
                if let Some(anchors) = &mut found.anchors {
                    anchors.base(record, masters, name);
                }
                continue;
            }
            if &record.signature == b"CELL" {
                let id = record_id(record.form_id, masters, name);
                if around.interiors.contains(&id)
                    && let Some(cell_name) = editor_id(record)
                {
                    self.names.insert(id, cell_name);
                }
                continue;
            }
            let Some(cell) = record
                .groups
                .iter()
                .find(|group| group.group_type == group_type::CELL_CHILDREN)
                .map(|group| record_id(group.label, masters, name))
                .filter(|cell| around.interiors.contains(cell))
            else {
                continue;
            };
            let place = Place::Interior { cell };
            if cut_anchors::PLACED.contains(&record.signature)
                && let Some(anchors) = &mut found.anchors
            {
                anchors.placed(record, masters, name, place.clone(), |_| true);
            }
            if &record.signature == b"ACHR" {
                continue;
            }
            if &record.signature == b"REFR" {
                found
                    .destinations
                    .placed(record, masters, name, localized, || place, |_| true);
                continue;
            }
            let place_name = match &place {
                Place::Interior { cell } => self.names.get(cell).cloned(),
                Place::Exterior { .. } => None,
            };
            found.push_version(version(record, masters, name, place, place_name));
        }
    }
}

/// Reads the chosen interior cells of every plugin, for every job that asks
/// for some: a plugin is read once, for the cells of all of them.
fn inside(plugins: &[(String, PathBuf)], jobs: &mut [Job<'_>]) {
    let mut states: Vec<Option<Inside>> = jobs
        .iter()
        .map(|job| {
            job.wants_inside().then(|| Inside {
                numbers: job
                    .around
                    .interiors
                    .iter()
                    .map(|cell| cell.local_id)
                    .collect(),
                names: HashMap::new(),
                exact: false,
            })
        })
        .collect();
    let all_numbers: BTreeSet<u32> = states
        .iter()
        .flatten()
        .flat_map(|state| state.numbers.iter().copied())
        .collect();
    for state in states.iter_mut().flatten() {
        state.exact = state.numbers == all_numbers;
    }
    let descend = |group: GroupLabel| {
        !CHILDREN.contains(&group.group_type) || all_numbers.contains(&(group.label & 0x00FF_FFFF))
    };
    let anchored = jobs.iter().any(|job| job.found.anchors.is_some());
    let request = plugin::Request {
        flat: if anchored {
            &FLAT_ANCHORED
        } else {
            &destinations::BASES
        },
        nested: &[*b"CELL"],
        nested_records: if anchored {
            &[*b"CELL", NAVMESH, *b"REFR", *b"ACHR"]
        } else {
            &[*b"CELL", NAVMESH, *b"REFR"]
        },
        nested_overrides: &[],
    };
    let wanted: Vec<bool> = plugins
        .iter()
        .map(|(name, _)| {
            jobs.iter()
                .zip(&states)
                .any(|(job, state)| state.is_some() && job.reads(name))
        })
        .collect();
    let read = |index: usize| -> Option<Plugin> {
        if !*wanted.get(index)? {
            return None;
        }
        let (_, path) = plugins.get(index)?;
        read_where(path, &request, &descend)
    };
    cells::read_ordered(plugins.len(), &read, &mut |index, read: Option<Plugin>| {
        let (Some(read), Some((name, _))) = (read, plugins.get(index)) else {
            return;
        };
        let many = read.records.len() >= MANY_RECORDS;
        each_job(jobs, &mut states, name, many, &|job, state| {
            state.take(&mut job.found, job.around, name, &read);
        });
    });
}

/// One plugin's version of a navigation mesh; `None` in the second place
/// if it deletes the mesh or its geometry cannot be read.
fn version(
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    place: Place,
    place_name: Option<String>,
) -> (RecordId, Option<NavmeshShape>, BTreeSet<u32>) {
    let id = record_id(record.form_id, masters, plugin_name);
    let geometry = (record.flags & FLAG_DELETED == 0)
        .then(|| navmesh::record_geometry(record))
        .flatten();
    let swimming = geometry
        .as_ref()
        .map_or_default(|geometry| geometry.water.iter().copied().collect());
    let shape =
        geometry.map(|geometry| shape_of(&geometry, &id, masters, plugin_name, place, place_name));
    (id, shape, swimming)
}

/// The mesh `id` of the plugin `plugin_name` with the masters `masters`,
/// from its geometry.
pub(crate) fn shape_of(
    geometry: &navmesh::Geometry,
    id: &RecordId,
    masters: &[String],
    plugin_name: &str,
    place: Place,
    place_name: Option<String>,
) -> NavmeshShape {
    NavmeshShape {
        id: id.clone(),
        plugin: plugin_name.to_owned(),
        used: false,
        place,
        place_name,
        vertices: geometry
            .vertices
            .iter()
            .map(|vertex| vertex.map(whole))
            .collect(),
        triangles: geometry
            .triangles
            .iter()
            .map(|triangle| triangle.map(u32::from))
            .collect(),
        edges: geometry
            .edges
            .iter()
            .map(|edges| {
                edges.map(|beyond| match beyond {
                    navmesh::Beyond::Nothing => Beyond::Nothing,
                    navmesh::Beyond::Triangle(triangle) => Beyond::Triangle(triangle.into()),
                    navmesh::Beyond::Link { navmesh, triangle } => Beyond::Link {
                        navmesh: record_id(navmesh, masters, plugin_name),
                        triangle: triangle.into(),
                    },
                })
            })
            .collect(),
        doors: geometry
            .doors
            .iter()
            .map(|(triangle, door)| (u32::from(*triangle), record_id(*door, masters, plugin_name)))
            .collect(),
    }
}

/// Every navigation mesh the plugin `name` at `path` carries, whatever
/// cell it lies in: what a plugin written by Mod Mallet holds, read as the
/// game reads it. Each mesh's place is its cell, inside or outside. Empty
/// if the plugin cannot be read.
pub fn read_written(name: &str, path: &Path) -> Vec<NavmeshShape> {
    let request = plugin::Request {
        flat: &[],
        nested: &[*b"WRLD", *b"CELL"],
        nested_records: &[NAVMESH],
        nested_overrides: &[],
    };
    let Some(read) = read_where(path, &request, &|_| true) else {
        return Vec::new();
    };
    let masters = &read.header.masters;
    read.records
        .iter()
        .filter(|record| record.signature == NAVMESH)
        .filter_map(|record| {
            let cell = record
                .groups
                .iter()
                .find(|group| group.group_type == group_type::CELL_CHILDREN)
                .map(|group| record_id(group.label, masters, name))?;
            version(record, masters, name, Place::Interior { cell }, None).1
        })
        .collect()
}

/// The chosen cell a record is placed in, by its worldspace and position.
fn cell_of<'a>(
    record: &Record,
    masters: &[String],
    plugin_name: &str,
    cells: &'a HashMap<RecordId, (RecordId, (i32, i32))>,
) -> Option<&'a (RecordId, (i32, i32))> {
    let cell = record
        .groups
        .iter()
        .find(|group| group.group_type == group_type::CELL_CHILDREN)?;
    cells.get(&record_id(cell.label, masters, plugin_name))
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;

    use mallet_core::facts::navmeshes::PlacedAnchorKind;
    use mallet_formats_bethesda::fixture::{self, RecordSpec};
    use proptest::prelude::*;

    use super::*;

    /// A navigation mesh field with one triangle at height `z`.
    fn surface(z: f32) -> Vec<u8> {
        surface_flagged(z, 0)
    }

    /// As [`surface`], the triangle carrying `flags`.
    fn surface_flagged(z: f32, flags: u16) -> Vec<u8> {
        let mut data = 12u32.to_le_bytes().to_vec();
        data.extend([0; 12]);
        data.extend(3u32.to_le_bytes());
        for vertex in [[0.0, 0.0, z], [100.0, 0.0, z], [0.0, 100.0, z]] {
            for value in vertex {
                data.extend(f32::to_le_bytes(value));
            }
        }
        data.extend(1u32.to_le_bytes());
        for vertex in [0u16, 1, 2] {
            data.extend(vertex.to_le_bytes());
        }
        data.extend([0; 6]);
        data.extend(flags.to_le_bytes());
        data.extend([0; 2]);
        data.extend([0; 8]);
        data
    }

    fn heights(offset: f32) -> Vec<u8> {
        let mut data = offset.to_le_bytes().to_vec();
        data.extend(vec![0u8; 33 * 33]);
        data.extend([0; 3]);
        data
    }

    fn world() -> RecordSpec {
        RecordSpec::new(*b"WRLD", 0x0000_003C).with(*b"EDID", fixture::zstring("Tamriel"))
    }

    /// The game: a navigation mesh and land outside in cell (5, 3), and
    /// one inside the inn.
    fn game() -> Vec<u8> {
        let inn = RecordSpec::new(*b"CELL", 0x0000_0100).with(*b"EDID", fixture::zstring("Inn"));
        let field = RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        let far = RecordSpec::new(*b"CELL", 0x0000_0300).with(*b"XCLC", fixture::cell_grid(40, 40));
        fixture::plugin_with_raw_groups(
            &[],
            0,
            &[
                fixture::interior_cells(&[(
                    inn,
                    vec![RecordSpec::new(NAVMESH, 0x0000_0110).with(*b"NVNM", surface(10.0))],
                )]),
                fixture::worldspace(
                    &world(),
                    &[
                        (
                            field,
                            vec![
                                RecordSpec::new(NAVMESH, 0x0000_0210).with(*b"NVNM", surface(64.0)),
                                RecordSpec::new(*b"LAND", 0x0000_0211).with(*b"VHGT", heights(1.0)),
                            ],
                        ),
                        (
                            far,
                            vec![
                                RecordSpec::new(NAVMESH, 0x0000_0310).with(*b"NVNM", surface(0.0)),
                            ],
                        ),
                    ],
                ),
            ],
        )
    }

    /// A mod that changes the outside mesh of the game.
    fn a_mod() -> Vec<u8> {
        let field = RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(
                &world(),
                &[(
                    field,
                    vec![
                        RecordSpec::new(NAVMESH, 0x0000_0210)
                            .with(*b"NVNM", surface(80.0))
                            .compressed(),
                    ],
                )],
            )],
        )
    }

    fn setup() -> (tempfile::TempDir, Vec<(String, PathBuf)>) {
        crate::test_support::plugin_files(&[("Skyrim.esm", game()), ("Docks.esp", a_mod())])
    }

    #[test]
    fn readings_made_in_one_pass_find_what_each_finds_alone() {
        let (_directory, mut plugins) = crate::test_support::plugin_files(&[
            ("Skyrim.esm", game()),
            ("Docks.esp", a_mod()),
            ("Docks - Mod Mallet Paths.esp", a_mod()),
        ]);
        // More plugins than threads, so that the readers run ahead.
        let (_more, extra) = crate::test_support::plugin_files(
            &(0..40)
                .map(|number| (format!("Extra{number}.esp"), a_mod()))
                .collect::<Vec<_>>()
                .iter()
                .map(|(name, data)| (name.as_str(), data.clone()))
                .collect::<Vec<_>>(),
        );
        plugins.extend(extra);
        let inn = BTreeSet::from([RecordId::new("skyrim.esm", 0x100)]);
        let arounds = [
            Around {
                worlds: BTreeMap::from([("tamriel".to_owned(), BTreeSet::from([(5, 3)]))]),
                interiors: inn.clone(),
            },
            Around {
                worlds: BTreeMap::from([("Tamriel".to_owned(), BTreeSet::from([(40, 40)]))]),
                interiors: BTreeSet::new(),
            },
            Around {
                worlds: BTreeMap::new(),
                interiors: inn,
            },
            Around {
                worlds: BTreeMap::from([(
                    "Tamriel".to_owned(),
                    BTreeSet::from([(5, 3), (40, 40)]),
                )]),
                interiors: BTreeSet::new(),
            },
            Around::default(),
        ];
        let without_paths: Vec<(String, PathBuf)> = plugins
            .iter()
            .filter(|(name, _)| !crate::swap::is_paths_plugin(name))
            .cloned()
            .collect();
        let mut readings = Vec::new();
        let mut alone = Vec::new();
        for around in &arounds {
            for paths_plugins in [true, false] {
                readings.push(Reading {
                    around,
                    paths_plugins,
                });
                let read = if paths_plugins {
                    &plugins
                } else {
                    &without_paths
                };
                alone.push(read_plugins_with_destinations(read, around));
            }
        }
        assert_eq!(read_batch(&plugins, &readings), alone);
        assert!(alone.iter().any(|(near, _)| !near.navmeshes.is_empty()));
    }

    /// A version as compared: the mesh, the plugin of the version, whether
    /// it is used, where it lies and the height of its first corner.
    type Version<'a> = (&'a str, u32, &'a str, bool, Option<&'a str>, i32);

    #[test]
    fn every_version_of_the_meshes_in_the_chosen_cells_is_read() {
        let (_directory, plugins) = setup();
        let around = Around {
            worlds: BTreeMap::from([("tamriel".to_owned(), BTreeSet::from([(5, 3)]))]),
            interiors: BTreeSet::from([RecordId::new("skyrim.esm", 0x100)]),
        };
        let near = read_plugins(&plugins, &around);

        let versions: Vec<Version<'_>> = near
            .navmeshes
            .iter()
            .map(|shape| {
                (
                    shape.id.plugin.as_str(),
                    shape.id.local_id,
                    shape.plugin.as_str(),
                    shape.used,
                    shape.place_name.as_deref(),
                    shape.vertices[0][2],
                )
            })
            .collect();
        assert_eq!(
            versions,
            vec![
                (
                    "skyrim.esm",
                    0x210,
                    "Skyrim.esm",
                    false,
                    Some("Tamriel 5,3"),
                    64
                ),
                (
                    "skyrim.esm",
                    0x210,
                    "Docks.esp",
                    true,
                    Some("Tamriel 5,3"),
                    80
                ),
                ("skyrim.esm", 0x110, "Skyrim.esm", true, Some("Inn"), 10),
            ]
        );
        assert_eq!(near.navmeshes[2].triangles, vec![[0, 1, 2]]);
        assert_eq!(
            near.navmeshes[0].place,
            Place::Exterior {
                worldspace: RecordId::new("skyrim.esm", 0x3C)
            }
        );
        // The ground: 8 units per step of the heights' offset.
        assert_eq!(near.ground.len(), 1);
        assert_eq!((near.ground[0].x, near.ground[0].y), (5, 3));
        assert_eq!(near.ground[0].heights.len(), 33 * 33);
        assert_eq!(near.ground[0].heights[0], 8);
    }

    #[test]
    fn the_ground_alone_is_the_ground_of_the_full_read() {
        let (_directory, plugins) = setup();
        let around = Around {
            worlds: BTreeMap::from([("tamriel".to_owned(), BTreeSet::from([(5, 3), (40, 40)]))]),
            interiors: BTreeSet::new(),
        };
        let full = read_plugins(&plugins, &around).ground;
        assert_eq!(full.len(), 1);
        assert_eq!(read_plugins_ground(&plugins, &around), full);
        // No cell chosen, no ground.
        assert_eq!(read_plugins_ground(&plugins, &Around::default()).len(), 0);
    }

    #[test]
    fn triangles_the_plugins_flag_as_water_are_listed_per_mesh() {
        let field = RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        let swimmers = fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0,
            &[fixture::worldspace(
                &world(),
                &[(
                    field,
                    vec![
                        RecordSpec::new(NAVMESH, 0x0000_0210)
                            .with(*b"NVNM", surface_flagged(0.0, 0x0800 | 0x0200)),
                    ],
                )],
            )],
        );
        let (_directory, plugins) =
            crate::test_support::plugin_files(&[("Skyrim.esm", game()), ("Harbour.esp", swimmers)]);
        let around = Around {
            worlds: BTreeMap::from([("tamriel".to_owned(), BTreeSet::from([(5, 3)]))]),
            interiors: BTreeSet::new(),
        };
        let (near, _, swimming) = read_plugins_swimming(&plugins, &around);
        assert_eq!(near.navmeshes.len(), swimming.len());
        let flagged: Vec<(&str, Vec<u32>)> = near
            .navmeshes
            .iter()
            .zip(&swimming)
            .map(|(shape, water)| (shape.plugin.as_str(), water.iter().copied().collect()))
            .collect();
        assert_eq!(
            flagged,
            vec![("Skyrim.esm", vec![]), ("Harbour.esp", vec![0])]
        );
    }

    #[test]
    fn meshes_of_fallout_3_and_new_vegas_are_read_from_their_fields() {
        let mut vertices = Vec::new();
        for vertex in [[0.0f32, 0.0, 32.0], [100.0, 0.0, 32.0], [0.0, 100.0, 32.0]] {
            for value in vertex {
                vertices.extend(value.to_le_bytes());
            }
        }
        let mut triangle = Vec::new();
        for value in [0u16, 1, 2, 0xFFFF, 0xFFFF, 0xFFFF, 0, 0] {
            triangle.extend(value.to_le_bytes());
        }
        let mut door = 0x0000_0120u32.to_le_bytes().to_vec();
        door.extend([0; 4]);
        let mut data = 0x0000_0100u32.to_le_bytes().to_vec();
        for count in [3u32, 1, 0, 0, 1] {
            data.extend(count.to_le_bytes());
        }
        let vault =
            RecordSpec::new(*b"CELL", 0x0000_0100).with(*b"EDID", fixture::zstring("Vault101"));
        let mesh = RecordSpec::new(NAVMESH, 0x0000_0110)
            .with(*b"NVER", 11u32.to_le_bytes().to_vec())
            .with(*b"DATA", data)
            .with(*b"NVVX", vertices)
            .with(*b"NVTR", triangle)
            .with(*b"NVDP", door);
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[fixture::interior_cells(&[(vault, vec![mesh])])],
        );
        let (_directory, plugins) = crate::test_support::plugin_files(&[("Fallout3.esm", game)]);
        let around = Around {
            worlds: BTreeMap::new(),
            interiors: BTreeSet::from([RecordId::new("fallout3.esm", 0x100)]),
        };
        let near = read_plugins(&plugins, &around);

        let [shape] = near.navmeshes.as_slice() else {
            panic!("expected one mesh, got {:?}", near.navmeshes);
        };
        assert_eq!(shape.place_name.as_deref(), Some("Vault101"));
        assert_eq!(shape.triangles, vec![[0, 1, 2]]);
        assert_eq!(shape.vertices[1], [100, 0, 32]);
        assert_eq!(shape.doors, vec![(0, RecordId::new("fallout3.esm", 0x120))]);
    }

    #[test]
    fn the_doors_and_furniture_of_the_chosen_cells_are_read() {
        let directory = tempfile::tempdir().unwrap();
        let door = RecordSpec::new(*b"DOOR", 0x0000_0050).with(*b"EDID", fixture::zstring("Door"));
        let bed = RecordSpec::new(*b"FURN", 0x0000_0051).with(*b"EDID", fixture::zstring("Bed"));
        let bases = fixture::group(
            *b"DOOR",
            0,
            &[fixture::record(&door), fixture::record(&bed)].concat(),
        );
        let inn = RecordSpec::new(*b"CELL", 0x0000_0100).with(*b"EDID", fixture::zstring("Inn"));
        let field = RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        let mut xtel = 0x0000_0211u32.to_le_bytes().to_vec();
        xtel.extend([0; 28]);
        let inner_door = fixture::reference(0x0000_0111, 0x50, [1.0, 2.0, 3.0], [0.0; 3], None)
            .with(*b"XTEL", xtel);
        let mut xtel = 0x0000_0111u32.to_le_bytes().to_vec();
        xtel.extend([0; 28]);
        let outer_door = fixture::reference(
            0x0000_0211,
            0x50,
            [5.0 * 4096.0 + 10.0, 3.0 * 4096.0 + 10.0, 0.0],
            [0.0; 3],
            None,
        )
        .with(*b"XTEL", xtel);
        // A bed in a cell that was not chosen.
        let far_bed = fixture::reference(0x0000_0212, 0x51, [0.0, 0.0, 0.0], [0.0; 3], None);
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[
                bases,
                fixture::interior_cells(&[(inn, vec![inner_door])]),
                fixture::worldspace(&world(), &[(field, vec![outer_door, far_bed])]),
            ],
        );
        let path = directory.path().join("Skyrim.esm");
        File::create(&path).unwrap().write_all(&game).unwrap();
        let around = Around {
            worlds: BTreeMap::from([("Tamriel".to_owned(), BTreeSet::from([(5, 3)]))]),
            interiors: BTreeSet::from([RecordId::new("skyrim.esm", 0x100)]),
        };
        let (_, found) =
            read_plugins_with_destinations(&[("Skyrim.esm".to_owned(), path)], &around);
        let summary: Vec<_> = found
            .iter()
            .map(|found| (found.id.local_id, found.kind, found.leads_to.clone()))
            .collect();
        assert_eq!(
            summary,
            vec![
                (
                    0x111,
                    mallet_core::reach::DestinationKind::Door,
                    Some(RecordId::new("skyrim.esm", 0x211))
                ),
                (
                    0x211,
                    mallet_core::reach::DestinationKind::Door,
                    Some(RecordId::new("skyrim.esm", 0x111))
                ),
            ]
        );
        assert_eq!(
            found.first().map(|found| found.place.clone()),
            Some(Place::Interior {
                cell: RecordId::new("skyrim.esm", 0x100)
            })
        );
    }

    #[test]
    fn activators_characters_and_markers_of_the_chosen_cells_are_anchors() {
        let directory = tempfile::tempdir().unwrap();
        let lever =
            RecordSpec::new(*b"ACTI", 0x0000_0060).with(*b"EDID", fixture::zstring("Lever"));
        let marker = RecordSpec::new(*b"STAT", 0x0000_0061)
            .with(*b"MODL", fixture::zstring("Markers\\XMarker.nif"));
        let bases = [
            fixture::group(*b"ACTI", 0, &fixture::record(&lever)),
            fixture::group(*b"STAT", 0, &fixture::record(&marker)),
        ];
        let inn = RecordSpec::new(*b"CELL", 0x0000_0100).with(*b"EDID", fixture::zstring("Inn"));
        let field = RecordSpec::new(*b"CELL", 0x0000_0200).with(*b"XCLC", fixture::cell_grid(5, 3));
        let there = [5.0 * 4096.0 + 10.0, 3.0 * 4096.0 + 10.0, 0.0];
        let inside_lever = fixture::reference(0x0000_0111, 0x60, [1.0, 2.0, 3.0], [0.0; 3], None);
        let outside_lever = fixture::reference(0x0000_0211, 0x60, there, [0.0; 3], None);
        let outside_marker = fixture::reference(0x0000_0212, 0x61, there, [0.0; 3], None);
        let mut character = fixture::reference(0x0000_0213, 0x99, there, [0.0; 3], None);
        character.signature = *b"ACHR";
        // A character in a cell that was not chosen.
        let mut far = fixture::reference(0x0000_0214, 0x99, [0.0; 3], [0.0; 3], None);
        far.signature = *b"ACHR";
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[
                bases[0].clone(),
                bases[1].clone(),
                fixture::interior_cells(&[(inn, vec![inside_lever])]),
                fixture::worldspace(
                    &world(),
                    &[(field, vec![outside_lever, outside_marker, character, far])],
                ),
            ],
        );
        let path = directory.path().join("Skyrim.esm");
        File::create(&path).unwrap().write_all(&game).unwrap();
        let around = Around {
            worlds: BTreeMap::from([("Tamriel".to_owned(), BTreeSet::from([(5, 3)]))]),
            interiors: BTreeSet::from([RecordId::new("skyrim.esm", 0x100)]),
        };
        let plugins = [("Skyrim.esm".to_owned(), path)];
        let (_, destinations, anchors) = read_plugins_anchored(&plugins, &around);
        assert_eq!(destinations, Vec::new());
        let summary: Vec<_> = anchors
            .iter()
            .map(|anchor| (anchor.id.local_id, anchor.kind))
            .collect();
        assert_eq!(
            summary,
            vec![
                (0x111, PlacedAnchorKind::Activator),
                (0x211, PlacedAnchorKind::Activator),
                (0x212, PlacedAnchorKind::Marker),
                (0x213, PlacedAnchorKind::NpcStart),
            ]
        );
        // The plain reader reads what it read before, and no anchors.
        let plain = read_plugins_with_destinations(&plugins, &around);
        let anchored = read_plugins_anchored(&plugins, &around);
        assert_eq!(plain.0, anchored.0);
        assert_eq!(plain.1, anchored.1);
    }

    #[test]
    fn the_water_of_a_cell_is_its_own_or_its_worldspace_s() {
        let mut world_heights = (-27_000f32).to_le_bytes().to_vec();
        world_heights.extend((-14_000f32).to_le_bytes());
        let world = world().with(*b"DNAM", world_heights);
        let cell = |form_id: u32, x: i32, own: Option<f32>| {
            let mut spec = RecordSpec::new(*b"CELL", form_id)
                .with(*b"XCLC", fixture::cell_grid(x, 3))
                .with(*b"DATA", vec![0x02, 0]);
            if let Some(height) = own {
                spec = spec.with(*b"XCLW", height.to_le_bytes().to_vec());
            }
            spec
        };
        let land = |form_id: u32| RecordSpec::new(*b"LAND", form_id).with(*b"VHGT", heights(0.0));
        let game = fixture::plugin_with_raw_groups(
            &[],
            0,
            &[fixture::worldspace(
                &world,
                &[
                    (cell(0x200, 5, None), vec![land(0x201)]),
                    (cell(0x300, 6, Some(-13_500.0)), vec![land(0x301)]),
                ],
            )],
        );
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("Skyrim.esm");
        File::create(&path).unwrap().write_all(&game).unwrap();
        let around = Around {
            worlds: BTreeMap::from([("Tamriel".to_owned(), BTreeSet::from([(5, 3), (6, 3)]))]),
            interiors: BTreeSet::new(),
        };
        let near = read_plugins(&[("Skyrim.esm".to_owned(), path)], &around);
        let water: Vec<(i32, Option<i32>)> = near
            .ground
            .iter()
            .map(|cell| (cell.x, cell.water))
            .collect();
        assert_eq!(water, vec![(5, Some(-14_000)), (6, Some(-13_500))]);
    }

    #[test]
    fn nothing_chosen_reads_nothing() {
        let (_directory, plugins) = setup();
        assert_eq!(
            read_plugins(&plugins, &Around::default()),
            NearHidden::default()
        );
    }

    proptest! {
        #[test]
        fn never_panics_on_arbitrary_blocks(
            group_type in 0u32..10,
            label in any::<u32>(),
            x in -100i32..100,
            y in -100i32..100,
        ) {
            let _ = holds_any(GroupLabel { group_type, label }, &BTreeSet::from([(x, y)]));
        }
    }
}
