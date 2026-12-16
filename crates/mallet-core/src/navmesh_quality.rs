//! How good generated navigation meshes are, measured against the game's
//! own (the benchmark behind `cargo xtask reference-places`).

use serde::{Deserialize, Serialize};

/// How well generated paths match the game's own in one place.
///
/// All numbers are rounded, so that a run that changes nothing writes the
/// same text.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NavmeshQuality {
    /// How many triangles the game's own mesh has in the place.
    pub reference_triangles: usize,
    /// How many triangles the generated paths have there.
    pub generated_triangles: usize,
    /// The area the generated paths cover, as a share of the area the
    /// game's own cover: 1 is the same amount of ground.
    pub area_ratio: f64,
    /// How much of the covered ground both have, at about the same height:
    /// the intersection over the union of the two on a grid, 0 to 1.
    pub overlap: f64,
    /// How far, on average, the edges that end the generated paths (walls
    /// and drops) lie from those of the game's, in game units, both ways.
    /// `None` where either has no such edge.
    pub wall_distance: Option<f64>,
    /// Which of the doors and map markers the game's paths reach the
    /// generated paths reach too. `None` where there are none to reach.
    pub reach: Option<ReachQuality>,
    /// The one number for the place, 0 to 100: overlap, wall distance and
    /// reach together.
    pub score: f64,
    /// Numbers added after the baseline of a benchmark was first kept, by
    /// name: a baseline without one is compared without it, so that a new
    /// number never breaks the comparison of the others.
    pub extra: std::collections::BTreeMap<String, f64>,
}

/// How many of the destinations the game's paths reach the generated
/// paths reach too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReachQuality {
    /// The doors and map markers the game's paths reach.
    pub reference: usize,
    /// Of those, the ones the generated paths reach.
    pub kept: usize,
}

/// One place of the benchmark with its scores: the paths generated from
/// nothing but the models and the land, and the paths regrown where a hole
/// was cut into the game's own.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlaceQuality {
    /// The place, as named in the benchmark.
    pub name: String,
    /// Generated with none of the game's paths as input. `None` if the
    /// place could not be read.
    pub from_scratch: Option<NavmeshQuality>,
    /// Generated where the middle of the place was cut out of the game's
    /// paths, which then are the only input to join. `None` if the place
    /// could not be read.
    pub regrown: Option<NavmeshQuality>,
}
