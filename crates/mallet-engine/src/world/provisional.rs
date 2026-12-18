//! A stand-in detector until the audit of the navigation meshes is
//! wired in (ADR 0124). It judges only what is simple and cheap: triangles
//! far below the land, triangles inside a solid object, and the areas the
//! meshes form. Its thresholds are those of the measurements, not
//! calibrated against the game's own meshes.

use std::collections::{BTreeMap, HashMap};

use mallet_analysis::walkways::{Hidden, Solids};
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
use mallet_core::facts::objects::Place;

use super::detect::{
    CellDetection, CellDetector, CellInput, ClassHit, MeshTriangles, TriangleClass,
};

/// How far below the land a triangle's corners and middle must all lie to
/// count as buried, in game units. Bethesda's own meshes sink up to this.
const BURIED_BELOW: f64 = 64.0;

/// The detector's version; change it with what it returns.
const VERSION: &str = "provisional-1";

/// See the module.
#[derive(Debug, Default, Clone, Copy)]
pub struct ProvisionalDetector;

impl CellDetector for ProvisionalDetector {
    fn version(&self) -> &str {
        VERSION
    }

    fn detect(&self, input: &CellInput<'_>) -> CellDetection {
        let used: Vec<&NavmeshShape> = input.navmeshes.iter().filter(|shape| shape.used).collect();
        if used.is_empty() {
            return CellDetection::default();
        }
        let hidden: Vec<Hidden<'_>> = input
            .objects
            .iter()
            .filter(|solid| !solid.passable)
            .map(|solid| Hidden {
                object: solid.object,
                mesh: solid.mesh.as_deref(),
                bounds: solid.bounds,
                kind: solid.kind,
            })
            .collect();
        let solids = Solids::of(&hidden);

        let mut judged: u32 = 0;
        let mut buried: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
        let mut in_object: BTreeMap<(String, String), Vec<u32>> = BTreeMap::new();
        for shape in &used {
            let outside = matches!(shape.place, Place::Exterior { .. });
            for (number, corners) in shape.triangles.iter().enumerate() {
                let at = |corner: u32| {
                    usize::try_from(corner)
                        .ok()
                        .and_then(|index| shape.vertices.get(index))
                        .copied()
                };
                let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2]))
                else {
                    continue;
                };
                judged = judged.saturating_add(1);
                let points = [a, b, c].map(|p| [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]);
                let centre = [
                    (points[0][0] + points[1][0] + points[2][0]) / 3.0,
                    (points[0][1] + points[1][1] + points[2][1]) / 3.0,
                    (points[0][2] + points[1][2] + points[2][2]) / 3.0,
                ];
                let key = (shape.id.to_string(), shape.plugin.to_lowercase());
                let number = u32::try_from(number).unwrap_or(u32::MAX);
                if outside
                    && let Some(ground) = input.ground
                    && points.iter().chain(std::iter::once(&centre)).all(|p| {
                        land_z(ground, p[0], p[1]).is_some_and(|z| z - p[2] > BURIED_BELOW)
                    })
                {
                    buried.entry(key).or_default().push(number);
                } else if solids.hold_triangle(points) {
                    in_object.entry(key).or_default().push(number);
                }
            }
        }
        let (components, closed_components) = areas(&used);
        let mut hits = Vec::new();
        for (class, found) in [
            (TriangleClass::Buried, buried),
            (TriangleClass::InObject, in_object),
        ] {
            if found.is_empty() {
                continue;
            }
            let count = found
                .values()
                .map(|t| u32::try_from(t.len()).unwrap_or(u32::MAX))
                .sum();
            hits.push(ClassHit {
                class,
                count,
                meshes: found
                    .into_iter()
                    .map(|((navmesh, plugin), triangles)| MeshTriangles {
                        navmesh,
                        plugin,
                        triangles,
                    })
                    .collect(),
            });
        }
        CellDetection {
            judged,
            hits,
            components,
            closed_components,
            inherited: 0,
            protected: Vec::new(),
            slits: 0,
        }
    }
}

/// The height of the land at a point of the cell, if the point is in it.
fn land_z(ground: &GroundCell, x: f64, y: f64) -> Option<f64> {
    if ground.heights.len() < 33 * 33 {
        return None;
    }
    let fx = (x - f64::from(ground.x) * 4096.0) / 128.0;
    let fy = (y - f64::from(ground.y) * 4096.0) / 128.0;
    if !(0.0..=32.0).contains(&fx) || !(0.0..=32.0).contains(&fy) {
        return None;
    }
    // Both are in 0..=32 here, so the conversions cannot lose anything.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let (ix, iy) = ((fx.floor() as usize).min(31), (fy.floor() as usize).min(31));
    #[allow(clippy::cast_precision_loss)]
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let h = |row: usize, column: usize| {
        ground
            .heights
            .get(row * 33 + column)
            .map(|height| f64::from(*height))
    };
    let south = h(iy, ix)? * (1.0 - tx) + h(iy, ix + 1)? * tx;
    let north = h(iy + 1, ix)? * (1.0 - tx) + h(iy + 1, ix + 1)? * tx;
    Some(south * (1.0 - ty) + north * ty)
}

fn find(parent: &mut [usize], mut a: usize) -> usize {
    while let Some(&up) = parent.get(a) {
        if up == a {
            break;
        }
        let grand = parent.get(up).copied().unwrap_or(up);
        if let Some(slot) = parent.get_mut(a) {
            *slot = grand;
        }
        a = grand;
    }
    a
}

/// How many areas the triangles of `used` form, and how many of them have
/// no door and no link to a mesh outside the cell.
fn areas(used: &[&NavmeshShape]) -> (u32, u32) {
    let mut offsets = Vec::with_capacity(used.len());
    let mut total = 0usize;
    for shape in used {
        offsets.push(total);
        total += shape.triangles.len();
    }
    let mut parent: Vec<usize> = (0..total).collect();
    let mut leaves = vec![false; total];
    let slot_of: HashMap<&RecordId, usize> = used
        .iter()
        .enumerate()
        .map(|(slot, shape)| (&shape.id, slot))
        .collect();
    let join = |parent: &mut Vec<usize>, a: usize, b: usize| {
        let (a, b) = (find(parent, a), find(parent, b));
        if let Some(slot) = parent.get_mut(a) {
            *slot = b;
        }
    };
    for (slot, shape) in used.iter().enumerate() {
        let base = offsets.get(slot).copied().unwrap_or(0);
        for (number, edges) in shape.edges.iter().enumerate() {
            let me = base + number;
            for edge in edges {
                match edge {
                    Beyond::Triangle(other) => {
                        let other = usize::try_from(*other).unwrap_or(usize::MAX);
                        if other < shape.triangles.len() {
                            join(&mut parent, me, base + other);
                        }
                    }
                    Beyond::Link { navmesh, triangle } => match slot_of.get(navmesh) {
                        Some(&other_slot) => {
                            let other_base = offsets.get(other_slot).copied().unwrap_or(0);
                            let other = usize::try_from(*triangle).unwrap_or(usize::MAX);
                            if used
                                .get(other_slot)
                                .is_some_and(|other_shape| other < other_shape.triangles.len())
                            {
                                join(&mut parent, me, other_base + other);
                            }
                        }
                        None => {
                            if let Some(flag) = leaves.get_mut(me) {
                                *flag = true;
                            }
                        }
                    },
                    Beyond::Nothing => {}
                }
            }
            if shape
                .doors
                .iter()
                .any(|(triangle, _)| usize::try_from(*triangle).is_ok_and(|t| t == number))
                && let Some(flag) = leaves.get_mut(me)
            {
                *flag = true;
            }
        }
    }
    let mut roots: BTreeMap<usize, bool> = BTreeMap::new();
    for me in 0..total {
        let root = find(&mut parent, me);
        let leaf = leaves.get(me).copied().unwrap_or(false);
        *roots.entry(root).or_default() |= leaf;
    }
    let closed = roots.values().filter(|leaf| !**leaf).count();
    (
        u32::try_from(roots.len()).unwrap_or(u32::MAX),
        u32::try_from(closed).unwrap_or(u32::MAX),
    )
}
