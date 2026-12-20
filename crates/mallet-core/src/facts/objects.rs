//! Objects placed in the world, and what they are.
//!
//! A plugin places an object by writing a reference: which base object
//! (a house, a tree, a chest), where, turned how far and how large. The
//! base object brings its size, the box that encloses its model. That is
//! enough to tell whether two objects stand in the same spot.

use super::RecordId;

/// The placed objects of a setup that mods put there, as the game will
/// show them, and the base objects and places they refer to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectFacts {
    /// Objects placed by mods, in the version the game uses. Objects of the
    /// game itself are included only where a mod moved, turned, resized
    /// or swapped them for another base object. Objects that the winning
    /// version deletes or switches off are not included.
    pub placed: Vec<PlacedObject>,
    /// Objects of the game that a mod deletes or switches off in the
    /// version the game uses, with how the game has them. Kept so that
    /// what a mod took from the game can be told and brought back.
    pub removed_game_objects: Vec<RemovedGameObject>,
    /// The base objects the placed objects refer to, in the version the
    /// game uses.
    pub bases: Vec<BaseObject>,
    /// The internal names of the cells and worldspaces the objects are in,
    /// where they have one.
    pub place_names: Vec<PlaceName>,
    /// How many objects of the game a mod changes whose own version could
    /// not be found, so that what the change does is unknown. They are
    /// left out of the lists above.
    pub unresolved_game_objects: u32,
}

/// Where an object stands.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Place {
    /// In a closed space, such as a house or a cave: one cell.
    Interior {
        /// The cell.
        cell: RecordId,
    },
    /// Outside, in a worldspace. Coordinates are those of the whole
    /// worldspace, so objects near a cell border can be compared.
    Exterior {
        /// The worldspace.
        worldspace: RecordId,
    },
}

/// An object a plugin placed in the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlacedObject {
    /// The reference itself. Its plugin is the one that placed it first.
    pub id: RecordId,
    /// The plugin whose version of the reference the game uses, in the
    /// spelling of the load order.
    pub plugin: String,
    /// What is placed.
    pub base: RecordId,
    /// Where.
    pub place: Place,
    /// The position, in game units.
    pub position: [i32; 3],
    /// The rotation about the x, y and z axes, in thousandths of a radian.
    pub rotation: [i32; 3],
    /// The size relative to the base object, in thousandths.
    pub scale: i32,
    /// Whether the object is persistent: quests and scripts may refer to
    /// it wherever the player is.
    pub persistent: bool,
    /// Whether the object is a large reference, which the worldspace's
    /// distant view is built around.
    pub large: bool,
    /// For an object of the game itself that a mod moved, turned,
    /// resized or swapped for another base object: by which plugin, and
    /// how the game has it. The object then counts as that plugin's, while
    /// its record stays [`Self::id`]. `None` for the objects mods add.
    pub moved: Option<Moved>,
}

impl PlacedObject {
    /// The plugin the object counts as, in lower case: the one that placed
    /// it, or, for an object of the game, the one that changed it. Hiding
    /// or naming the object goes by [`Self::id`], never by this.
    pub fn owner(&self) -> &str {
        self.moved
            .as_ref()
            .map_or(&self.id.plugin, |moved| &moved.by)
    }
}

/// How a mod changed an object of the game: where it stands, or what it
/// is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The plugin whose version the game uses, in lower case.
    pub by: String,
    /// Where the game has it, or `None` if the game switches it off and
    /// the mod brings it in. Where the mod only swapped the base, about
    /// where it stands now.
    pub from: Option<Pose>,
    /// The game's base object, where the mod swapped it for another one,
    /// with another model; `None` where the base is the game's.
    pub base: Option<RecordId>,
    /// Every version of the object the load order has: see
    /// [`ObjectVersion`].
    pub versions: Vec<ObjectVersion>,
}

/// An object of the game that a mod deletes or switches off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovedGameObject {
    /// The plugin whose version the game uses, in lower case.
    pub by: String,
    /// Whether that version deletes it rather than switching it off.
    pub deleted: bool,
    /// The object as the game itself has it.
    pub game: PlacedObject,
    /// Every version of the object the load order has: see
    /// [`ObjectVersion`].
    pub versions: Vec<ObjectVersion>,
}

/// One plugin's version of an object of the game that mods change. An
/// object's versions come in load order: the last of the game's own
/// plugins first, then each mod's, the one the game uses last. The version
/// the game would use without some plugins is the last one by none of
/// them, which is what a decision takes back (ADR 0117).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectVersion {
    /// The plugin, in the spelling of the load order.
    pub plugin: String,
    /// What it places, where and how; `None` where this version deletes
    /// the object or switches it off.
    pub placed: Option<Placement>,
}

/// What a version of an object places, where and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    /// The base object.
    pub base: RecordId,
    /// Where.
    pub place: Place,
    /// How it stands.
    pub pose: Pose,
}

impl ObjectVersion {
    /// The version the game would use of an object whose versions are
    /// `versions` if the plugins for which `without` holds (given in lower
    /// case) were not loaded: the last version by none of them. `None` if
    /// every version is theirs.
    pub fn without<'v>(versions: &'v [Self], without: &dyn Fn(&str) -> bool) -> Option<&'v Self> {
        versions
            .iter()
            .rev()
            .find(|version| !without(&version.plugin.to_lowercase()))
    }
}

/// Where and how an object stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pose {
    /// The position, in game units.
    pub position: [i32; 3],
    /// The rotation about the x, y and z axes, in thousandths of a radian.
    pub rotation: [i32; 3],
    /// The size relative to the base object, in thousandths.
    pub scale: i32,
}

/// The kinds of base objects whose placement is compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseKind {
    /// A fixed object: a building, a wall, a rock.
    Static,
    /// A fixed object that moves in place, such as a waterwheel.
    MovableStatic,
    /// A group of fixed objects placed as one.
    StaticCollection,
    /// A tree or a bush.
    Tree,
    /// Something to sit or lie on.
    Furniture,
    /// A chest, a barrel, a wardrobe.
    Container,
    /// A door.
    Door,
    /// Something to interact with, such as a lever.
    Activator,
}

impl BaseKind {
    /// Whether the box around the model of an object of this kind stands
    /// for its shape where the model cannot be read: statics, doors,
    /// furniture, containers and activators are solid within their box. A
    /// static collection's box encloses the gaps between its parts, and a
    /// tree's its open crown, so theirs say nothing. The check of paths
    /// over hidden objects and every repair of them follow this one rule.
    pub fn box_is_solid(self) -> bool {
        matches!(
            self,
            Self::Static | Self::Furniture | Self::Container | Self::Door | Self::Activator
        )
    }
}

/// A base object: what can be placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseObject {
    /// The record.
    pub id: RecordId,
    /// Its internal name, if it has one.
    pub editor_id: Option<String>,
    /// The name players see, if the plugin keeps it as text (localized
    /// plugins keep it in separate string files, which are not read).
    pub name: Option<String>,
    /// Its model, below the data directory (`meshes/...`), lower case.
    pub model: Option<String>,
    /// What kind of object it is.
    pub kind: BaseKind,
    /// Whether the object is something one can see and bump into. Markers,
    /// trigger zones, light effects and small plants are not.
    pub solid: bool,
    /// Whether the object is a piece of landscape: a rock, a cliff, a tree,
    /// a snow drift. Such pieces are set into each other on purpose.
    pub natural: bool,
    /// The box that encloses its model, in game units, before it is
    /// turned and scaled.
    pub bounds: Bounds,
}

/// A box given by two opposite corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The corner with the smallest x, y and z.
    pub min: [i32; 3],
    /// The corner with the largest x, y and z.
    pub max: [i32; 3],
}

/// The internal name of a cell or worldspace.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlaceName {
    /// The cell or worldspace.
    pub id: RecordId,
    /// Its internal name.
    pub editor_id: String,
}
