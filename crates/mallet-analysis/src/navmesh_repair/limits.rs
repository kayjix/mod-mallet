//! The limits several parts of the path repair share, in one place, with
//! where each comes from.
//!
//! There is more than one slope limit, and they are not one number on
//! purpose: each answers another question. From the strictest to the
//! loosest, as the angle of a face against the level:
//!
//! | limit | angle | question |
//! |---|---|---|
//! | `Settings::land_slope` (generator) | 36 degrees | is this land ground the game lays paths on? |
//! | `Settings::slope` (generator) | 44 degrees | is this face of a model a floor? |
//! | [`WALKABLE_PART`] | about 45 degrees | is this part of a model ground the scan counts as without paths? |
//! | [`STANDS_ON`] | about 50 degrees | does a triangle that was laid lie on something to stand on? |
//! | [`MIN_UPWARD`] | 60 degrees | is a triangle laid between corners that exist still a floor? |
//!
//! The two of the generator are settings (`crate::navmesh_gen::Settings`)
//! and were swept against the benchmark of the reference places (24 to 44
//! degrees for the land, 40 and 44 for models; the feature book of the paths
//! has the numbers). The three here are fixed. They get looser down the
//! list because each looks at something further from the ground itself:
//! the generator at the solid world, the measure at a triangle over it, the
//! last check at a triangle whose corners were made for other triangles.
//!
//! A limit is the share of a face's normal that points up (1 for level, the
//! cosine of the angle), as `upward` gives it.

/// The least share of a new triangle's normal that points up: 0.5, a slope
/// of 60 degrees. The last check on a triangle a repair lays between
/// corners that are there already (laying over hidden objects, corner
/// joints, slits over roads, steps across, fills by hand): steeper is a
/// wall. As old as the repair over hidden objects, and looser than what the
/// generator calls a floor (44 degrees): such a triangle takes its slope
/// from corners that were not made for it.
pub(crate) const MIN_UPWARD: f64 = 0.5;

/// The least share of the normal of a part of a model that points up for the
/// scan of places without paths to count it as ground characters could walk
/// on: 0.7, about 45 degrees (ADR 0118). One degree more than the generator's
/// 44 for models, from the builder of ADR 0118 that the generator replaced;
/// the scan still uses it, either way up, since models do not all turn their
/// faces outwards.
pub(crate) const WALKABLE_PART: f64 = 0.7;

/// The least share of the normal of a face (of the land or a model) that
/// points up for a character to stand on it, and of a laid triangle not to
/// be told as steep, in the measure of what a build made: 0.64, about 50
/// degrees. Looser than the generator's 44: a triangle laid over a floor at
/// the generator's limit may tilt a little more than the floor does.
pub(crate) const STANDS_ON: f64 = 0.64;

/// New triangles smaller than this, in square game units, are not laid: 1,
/// a triangle without area to speak of. Corners are whole game units, so a
/// triangle with three different corners that are not in a line has at least
/// half a unit; this throws out only what rounding flattened.
pub(crate) const MIN_AREA: f64 = 1.0;

/// What `crate::tin::orient` gives (twice the area, with its sign) for the
/// smallest triangle that is laid into a gap between paths that exist, at a
/// corner joint or in a slit over a road, and for the smallest triangle
/// whose open edge a slit is looked for at: 128, an area of 64 square game
/// units, 64 times [`MIN_AREA`]. Such a triangle is laid to be walked over,
/// not to keep a net whole, so it has to be more than a splinter. Set with
/// the corner joints and taken over by the slits; no measurement stands
/// behind the number. (The two copies of it used to be documented as "twice
/// the smallest area", which reads as 2 where 128 is meant.)
pub(crate) const LEAST_FILL_DOUBLED: f64 = 128.0 * MIN_AREA;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slope_limits_get_looser_from_the_generator_to_the_last_check() {
        let settings = crate::navmesh_gen::Settings::skyrim(8.0);
        let up = |degrees: f64| degrees.to_radians().cos();
        assert!(settings.land_slope < settings.slope);
        assert!(up(settings.slope) > WALKABLE_PART);
        const { assert!(WALKABLE_PART > STANDS_ON) };
        const { assert!(STANDS_ON > MIN_UPWARD) };
        // The angles the docs name.
        assert!((WALKABLE_PART.acos().to_degrees() - 45.0).abs() < 1.0);
        assert!((STANDS_ON.acos().to_degrees() - 50.0).abs() < 1.0);
        assert!((MIN_UPWARD.acos().to_degrees() - 60.0).abs() < 1e-9);
    }

    #[test]
    fn the_smallest_fill_is_an_area_of_sixty_four() {
        assert!((LEAST_FILL_DOUBLED / 2.0 - 64.0).abs() < f64::EPSILON);
    }
}
