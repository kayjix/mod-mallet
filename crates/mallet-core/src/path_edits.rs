//! Small changes of the paths that the user makes by hand (ADR 0098).
//!
//! Where a mod's paths run through a wall, stop short of a door or leave a
//! gap between two paths, the user can mend that one spot in the 3D view
//! instead of opening the Creation Kit. Four tools, each a small change of
//! the meshes the game uses there:
//!
//! - **connect** two open edges of the paths, or an open edge and a door,
//!   with a strip of triangles;
//! - **block**: take triangles out of the paths;
//! - **fill** an outlined area with triangles on the ground or on the
//!   surface the outline was drawn on, joined to the paths around it;
//! - **attach a door** to the nearest triangle, so that characters step
//!   through it there.
//!
//! An edit is a decision like any other (ADR 0081): kept in the patch being
//! edited as `pathedit:<id>`, carried into its plugin of paths when it is
//! written, and undone by taking the decision back. The window asks the
//! engine first ([`PathEditCheck`]), which says what the edit does, where
//! characters then get to, or why it is refused.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ObjectRef;
use crate::paths_between::PathLocation;
use crate::reach::ReachChange;

/// The prefix of the patch choices that hold an edit of the paths: the
/// choice `pathedit:<id>`, with the edit's [`PathEdit::id`], holds the JSON
/// of the [`PathEdit`].
pub const PATHEDIT_PREFIX: &str = "pathedit:";

/// One edit of the paths, as the patch carries it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathEdit {
    /// Names the edit among the patch's choices; unique within a patch.
    pub id: String,
    /// When it was made, as a number that grows: the edits of a patch are
    /// made in this order, so that a later edit can build on the triangles
    /// an earlier one laid.
    pub order: u64,
    /// The cell it was made in: the meshes of that cell and those around
    /// are read.
    pub location: PathLocation,
    /// What it does.
    pub tool: PathTool,
}

/// What an edit of the paths does.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathTool {
    /// Joins an open edge of the paths to another one, or to a door, with
    /// a strip of triangles. Joined to a door, the strip's last triangle
    /// is where characters step through it.
    Connect {
        /// The open edge the strip starts at.
        from: PathEdge,
        /// Where it leads.
        to: ConnectTo,
    },
    /// Takes triangles out of the paths: they keep their numbers but lead
    /// nowhere, and doors on them can no longer be stepped through.
    Block {
        /// The triangles.
        triangles: Vec<PathTriangle>,
    },
    /// Lays triangles over an outlined area, joined to the open edges of
    /// the paths along and inside it. Where the outline lies on the land,
    /// the triangles follow the land; elsewhere, as on a deck or a floor,
    /// they run between the outline's points.
    Fill {
        /// The outline, three or more points in whole game units, in the
        /// coordinates of the worldspace or the cell, in either direction.
        outline: Vec<[i32; 3]>,
    },
    /// Makes a triangle the place where characters step through a door.
    AttachDoor {
        /// The placed door.
        door: ObjectRef,
        /// The triangle; `None` for the nearest one on which one can
        /// stand.
        triangle: Option<PathTriangle>,
    },
}

/// Where a strip of [`PathTool::Connect`] leads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ConnectTo {
    /// Another open edge of the paths.
    Edge {
        /// The edge.
        edge: PathEdge,
    },
    /// A placed door: the strip ends in front of it and characters step
    /// through it there.
    Door {
        /// The door.
        door: ObjectRef,
    },
}

/// A triangle of a navigation mesh as the window picks it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathTriangle {
    /// The mesh, by the plugin that first defined it and its number there,
    /// such as `skyrim.esm:0F33C4`.
    pub navmesh: String,
    /// The triangle, by its number in the version the game uses.
    pub triangle: u32,
    /// Its three corners, in whole game units. The engine fills them in;
    /// a stored edit finds its triangle by them when the numbers changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corners: Option<[[i32; 3]; 3]>,
}

/// An edge of a triangle of a navigation mesh, as the window picks it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathEdge {
    /// The mesh, as in [`PathTriangle::navmesh`].
    pub navmesh: String,
    /// The triangle, by its number in the version the game uses.
    pub triangle: u32,
    /// Which edge: 0 from the triangle's first corner to its second, 1
    /// from the second to the third, 2 from the third to the first.
    pub edge: u8,
    /// The edge's two corners in that order, in whole game units. The
    /// engine fills them in, as for [`PathTriangle::corners`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corners: Option<[[i32; 3]; 2]>,
}

/// The doors of a place, for the tools that attach a door or lead a strip
/// to one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathDoors {
    /// The doors placed in the cells read, in the version the game uses.
    pub doors: Vec<PathDoor>,
}

/// A placed door and whether the paths lead through it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathDoor {
    /// The placed door.
    pub door: ObjectRef,
    /// Its name, where known.
    pub name: Option<String>,
    /// Whether [`Self::name`] is the one players see, not the editor's.
    #[serde(default)]
    pub spoken: bool,
    /// Where it stands, in whole game units.
    pub position: [i32; 3],
    /// Whether a triangle of the paths the game uses names it: characters
    /// step through it there.
    pub connected: bool,
}

/// What an edit of the paths would do, or why it is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PathEditCheck {
    /// The edit as the patch is to keep it: with the corners of the
    /// triangles and edges it names filled in.
    pub edit: PathEdit,
    /// Why it is refused; `None` if it can be made.
    pub refused: Option<PathEditRefusal>,
    /// The meshes it changes, as in [`PathTriangle::navmesh`]: those it
    /// lays triangles in or takes them out of, and their neighbours whose
    /// links lead onto them.
    pub navmeshes: Vec<String>,
    /// Triangles it takes out, three corners each, in whole game units.
    pub removed: Vec<[[i32; 3]; 3]>,
    /// Triangles it lays, likewise.
    pub added: Vec<[[i32; 3]; 3]>,
    /// Triangles that become where characters step through a door,
    /// likewise.
    pub door_triangles: Vec<[[i32; 3]; 3]>,
    /// The doors it concerns: those it attaches and those on triangles it
    /// takes out, with whether characters reach and use them before and
    /// after.
    pub doors: Vec<EditedDoor>,
    /// Places characters walk to that it puts out of reach, or to which
    /// the way becomes much longer (ADR 0059).
    pub lost: Vec<ReachChange>,
    /// Places characters walk to that it brings back within reach, or to
    /// which the way becomes much shorter. The outcome says what it was
    /// before: `cut-off` is reached again, `longer` is shorter again,
    /// `gone` has something to stand on again; `before` and `after` are
    /// the ways before and after the edit.
    pub gained: Vec<ReachChange>,
    /// Earlier edits of the patch in the cells read that are refused on
    /// the setup as it is now, by [`PathEdit::id`].
    pub earlier_refused: Vec<RefusedEdit>,
}

/// A door that an edit of the paths concerns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct EditedDoor {
    /// The placed door.
    pub door: ObjectRef,
    /// Its name, where known.
    pub name: Option<String>,
    /// Whether characters reach it and step through it before the edit.
    pub before: bool,
    /// Whether they do after it.
    pub after: bool,
}

/// An edit of the paths that is not made, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RefusedEdit {
    /// The edit, by [`PathEdit::id`].
    pub id: String,
    /// Why.
    pub reason: PathEditRefusal,
}

/// Why an edit of the paths is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum PathEditRefusal {
    /// The game is not one whose plugins Mod Mallet writes.
    UnsupportedGame,
    /// The setup or the cell could not be read.
    NotRead,
    /// A triangle or edge it names is not in the paths the game uses
    /// there, or no longer where it was: the setup changed, or it belongs
    /// to Mod Mallet's own plugin of paths.
    NotFound {
        /// The mesh, as in [`PathTriangle::navmesh`].
        navmesh: String,
        /// The triangle's number.
        triangle: u32,
    },
    /// The triangle is already taken out of the paths.
    TakenOut {
        /// The mesh.
        navmesh: String,
        /// The triangle's number.
        triangle: u32,
    },
    /// The edge already leads somewhere: only open edges are joined.
    EdgeNotOpen,
    /// The two edges are the same, or do not face each other: a strip
    /// between them would twist or cross itself.
    EdgesDoNotFace,
    /// No triangle was named to take out of the paths.
    NothingSelected,
    /// The strip, the outline or the number of triangles is larger than a
    /// small repair; such work is the Creation Kit's.
    TooLarge {
        /// How large, in game units for a length or a span, else in
        /// triangles.
        size: u32,
        /// The most that is done.
        most: u32,
    },
    /// Characters could not walk on it: steeper than about 60 degrees.
    TooSteep,
    /// It would lie on paths that are there already.
    Overlaps {
        /// How many of its triangles would.
        count: u32,
    },
    /// The outline crosses itself or encloses nothing.
    BadOutline,
    /// The outline cuts across an open edge of the paths it is to join, or
    /// two such edges cross: the new triangles could not run along that
    /// edge, so nothing would lead across it.
    CutsAcrossEdge,
    /// The filled area joins no path: nobody would reach it.
    JoinsNothing,
    /// No mesh the game uses lies in the cell where triangles would be
    /// laid: making a new mesh is the Creation Kit's work.
    NoMeshThere,
    /// The door was not found among the doors of the cells read.
    DoorNotFound,
    /// The door stands in another place than the paths it is to be joined
    /// to: another interior cell, another worldspace, or inside where the
    /// paths are outside.
    DoorElsewhere,
    /// Characters already step through the door on the paths.
    DoorAttached,
    /// No triangle on which one can stand lies near enough to the door.
    NoTriangleNear,
    /// A mesh would have more triangles or corners than it can hold.
    TooManyTriangles,
    /// The result would not hold together: an edge would lead onto a
    /// triangle that does not lead back. This guards against a mistake of
    /// Mod Mallet's; it is not expected.
    Inconsistent {
        /// How many edges.
        count: u32,
    },
    /// Another repair of the same patch changes a mesh it changes (the
    /// paths over hidden objects, or a mesh between mods); that repair is
    /// kept.
    OtherRepair {
        /// The mesh.
        navmesh: String,
    },
    /// A mesh it changes cannot be copied into a plugin.
    NotCopied,
}

/// Puts `edits` in the order they are made: by [`PathEdit::order`], then
/// by id.
pub fn sort_edits(edits: &mut [PathEdit]) {
    edits.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
}

impl PathEdit {
    /// The meshes the edit names, as in [`PathTriangle::navmesh`].
    pub fn named_navmeshes(&self) -> Vec<&str> {
        match &self.tool {
            PathTool::Connect { from, to } => {
                let mut named = vec![from.navmesh.as_str()];
                if let ConnectTo::Edge { edge } = to {
                    named.push(edge.navmesh.as_str());
                }
                named
            }
            PathTool::Block { triangles } => triangles
                .iter()
                .map(|triangle| triangle.navmesh.as_str())
                .collect(),
            PathTool::Fill { .. } => Vec::new(),
            PathTool::AttachDoor { triangle, .. } => triangle
                .iter()
                .map(|triangle| triangle.navmesh.as_str())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn edit(id: &str, order: u64) -> PathEdit {
        PathEdit {
            id: id.to_owned(),
            order,
            location: PathLocation::Interior {
                cell: "RiftenRatway01".to_owned(),
            },
            tool: PathTool::Block {
                triangles: vec![PathTriangle {
                    navmesh: "skyrim.esm:0F33C4".to_owned(),
                    triangle: 3,
                    corners: None,
                }],
            },
        }
    }

    #[test]
    fn edits_are_made_in_the_order_they_were_made() {
        let mut edits = vec![edit("b", 20), edit("c", 10), edit("a", 10)];
        sort_edits(&mut edits);
        let ids: Vec<&str> = edits.iter().map(|edit| edit.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "c", "b"]);
    }

    #[test]
    fn an_edit_reads_back_as_written() {
        let edit = PathEdit {
            tool: PathTool::Connect {
                from: PathEdge {
                    navmesh: "skyrim.esm:0F33C4".to_owned(),
                    triangle: 1,
                    edge: 2,
                    corners: Some([[0, 0, 0], [10, 0, 0]]),
                },
                to: ConnectTo::Door {
                    door: ObjectRef {
                        plugin: "House.esp".to_owned(),
                        local_id: 0x800,
                    },
                },
            },
            ..edit("x", 1)
        };
        let json = serde_json::to_string(&edit).unwrap();
        assert!(json.contains(r#""type":"connect""#), "{json}");
        assert_eq!(serde_json::from_str::<PathEdit>(&json).unwrap(), edit);
        assert_eq!(edit.named_navmeshes(), vec!["skyrim.esm:0F33C4"]);
    }

    proptest::proptest! {
        #[test]
        fn reading_an_edit_never_panics(value in ".{0,200}") {
            let _ = serde_json::from_str::<PathEdit>(&value);
        }
    }
}
