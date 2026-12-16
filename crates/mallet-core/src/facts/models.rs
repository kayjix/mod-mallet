//! The shapes of models, for telling whether two placed objects really
//! touch.
//!
//! The box around a model (ADR 0023) is a rough guess at its shape: an
//! arch or an L-shaped house leaves much of its box empty. Where two
//! objects of different mods meet by their boxes, the triangles of their
//! models decide (ADR 0039). Only the models of such objects are read.
//!
//! A model has two shapes: what the game draws and what it lets characters
//! and objects bump into, its Havok collision (ADR 0119). Where a model
//! has collision, that is what stops characters, so [`ModelMesh::solid`]
//! gives it; where it has none, the visible surface stands in.

use std::collections::BTreeMap;

/// The models whose shapes were read, by their path as the base objects
/// name them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelFacts {
    /// The shape of each model that could be read.
    pub meshes: BTreeMap<String, ModelMesh>,
}

impl ModelFacts {
    /// How many of the models have a collision of their own.
    #[must_use]
    pub fn with_collision(&self) -> usize {
        self.meshes
            .values()
            .filter(|mesh| mesh.collision.is_some())
            .count()
    }
}

/// The surface of a model: triangles between points, in the model's own
/// space and units, with every part of the model placed as the model
/// places it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelMesh {
    /// The points of what the game draws, in whole game units.
    pub points: Vec<[i32; 3]>,
    /// The triangles of what the game draws, three point numbers each.
    pub triangles: Vec<[u32; 3]>,
    /// The model's Havok collision, if it has one.
    pub collision: Option<CollisionMesh>,
}

/// The Havok collision of a model, as triangles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollisionMesh {
    /// The points, in whole game units.
    pub points: Vec<[i32; 3]>,
    /// The triangles, three point numbers each.
    pub triangles: Vec<[u32; 3]>,
}

impl ModelMesh {
    /// The shape that stops characters and objects: the collision where
    /// the model has one, else the visible surface, and whether it is the
    /// collision.
    #[must_use]
    pub fn solid(&self) -> (&[[i32; 3]], &[[u32; 3]], bool) {
        match &self.collision {
            Some(collision) => (&collision.points, &collision.triangles, true),
            None => (&self.points, &self.triangles, false),
        }
    }

    /// Whether the model has a visible surface.
    #[must_use]
    pub fn is_drawn(&self) -> bool {
        !self.triangles.is_empty()
    }
}
