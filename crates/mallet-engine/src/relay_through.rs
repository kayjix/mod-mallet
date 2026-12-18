//! The ways through a region laid anew (package 17).
//!
//! A region of paths laid anew has to carry characters where the old paths
//! carried them. Where a door or a map marker stands near, `rate` proves
//! that by reaching it. Where none does (a cellar's stairs in a place of
//! stacked paths, a stretch of wild land) it proved nothing, and the
//! result could be *okay* at best. A way through is the same proof without a
//! door: the triangles that stay around the region and that hung together
//! (in the paths as a whole, the cells around included) before must hang
//! together after it too, over what is laid anew.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use mallet_analysis::navmesh_repair::{Built, without_given_back};
use mallet_analysis::reachability::{SpotState, spots_reached};
use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::{Beyond, NavmeshShape, NearHidden, PlacedDestination};
use mallet_core::facts::objects::Place;

use crate::path_build::Made;

/// How many triangles a part of the new paths that is cut off from the rest
/// may have and still be a corner, not a lost way (about one small room).
const ISLAND: usize = 16;

/// A triangle of a mesh, by the mesh's place in the list and its number.
type Node = (usize, u32);

/// How many groups of the paths around a region hung together before it was
/// laid anew, and how many still do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Through {
    /// The groups that still hang together after the region is laid anew.
    pub(crate) kept: u32,
    /// The groups of two or more triangles that stay next to the triangles
    /// taken out and that hung together before.
    pub(crate) of: u32,
}

/// The meshes of `made` in one list: those of the game and mods (with the
/// repair applied where `after`), then the new ones.
struct Meshes<'a> {
    shapes: Vec<Option<&'a NavmeshShape>>,
    ids: HashMap<&'a RecordId, usize>,
}

impl<'a> Meshes<'a> {
    fn new(shapes: Vec<Option<&'a NavmeshShape>>) -> Self {
        let mut ids = HashMap::new();
        for (index, shape) in shapes.iter().enumerate() {
            if let Some(shape) = shape {
                ids.entry(&shape.id).or_insert(index);
            }
        }
        Self { shapes, ids }
    }

    /// Whether the triangle's mesh is in the list.
    fn has(&self, node: Node) -> bool {
        self.shapes.get(node.0).is_some_and(Option::is_some)
    }

    /// The paths that hang together, by a number for each triangle.
    fn components(&self) -> HashMap<Node, usize> {
        let mut found: HashMap<Node, usize> = HashMap::new();
        let mut next = 0usize;
        for (index, shape) in self.shapes.iter().enumerate() {
            let Some(shape) = shape else { continue };
            for number in 0..u32::try_from(shape.triangles.len()).unwrap_or(0) {
                if found.contains_key(&(index, number)) {
                    continue;
                }
                found.insert((index, number), next);
                let mut queue = VecDeque::from([(index, number)]);
                while let Some(node) = queue.pop_front() {
                    for beyond in self.beyond(node) {
                        if self.has(beyond) && found.insert(beyond, next).is_none() {
                            queue.push_back(beyond);
                        }
                    }
                }
                next += 1;
            }
        }
        found
    }

    /// The triangles that `node` leads to.
    fn beyond(&self, node: Node) -> Vec<Node> {
        let Some(shape) = self.shapes.get(node.0).copied().flatten() else {
            return Vec::new();
        };
        let Some(edges) = usize::try_from(node.1)
            .ok()
            .and_then(|number| shape.edges.get(number))
        else {
            return Vec::new();
        };
        edges
            .iter()
            .filter_map(|edge| match edge {
                Beyond::Nothing => None,
                Beyond::Triangle(number) => Some((node.0, *number)),
                Beyond::Link { navmesh, triangle } => {
                    self.ids.get(navmesh).map(|index| (*index, *triangle))
                }
            })
            .collect()
    }
}

/// The ways through the region of `made`, before and after.
pub(crate) fn through_ways(made: &Made) -> Through {
    let ways = ways_between(&made.near, &made.built);
    let kept = ways.values().filter(|whole| **whole).count();
    Through {
        kept: u32::try_from(kept).unwrap_or(u32::MAX),
        of: u32::try_from(ways.len()).unwrap_or(u32::MAX),
    }
}

/// Every way through the region that two or more triangles stay next to the
/// triangles taken out, by the part of the old paths it lay in, and whether
/// it hangs together still in the paths `built` makes.
fn ways_between(near: &NearHidden, built: &Built) -> BTreeMap<usize, bool> {
    let repair = &built.repair;
    let created = &built.created;
    let total = near.navmeshes.len() + created.len();
    let mut before: Vec<Option<&NavmeshShape>> = near
        .navmeshes
        .iter()
        .map(|shape| shape.used.then_some(shape))
        .collect();
    before.resize(total, None);
    let mut after = before.clone();
    for mesh in &repair.navmeshes {
        if let Some(slot) = after.get_mut(mesh.navmesh) {
            *slot = Some(&mesh.after);
        }
    }
    for (offset, mesh) in created.iter().enumerate() {
        if let Some(slot) = after.get_mut(near.navmeshes.len() + offset) {
            *slot = Some(&mesh.shape);
        }
    }
    let (before, after) = (Meshes::new(before), Meshes::new(after));
    let cut: HashSet<Node> = repair
        .navmeshes
        .iter()
        .flat_map(|mesh| mesh.removed.iter().map(|number| (mesh.navmesh, *number)))
        .collect();
    // The triangles that stay and touch a triangle taken out: where the
    // region is entered and left.
    let mut ports: BTreeSet<Node> = BTreeSet::new();
    for node in &cut {
        for next in before.beyond(*node) {
            if !cut.contains(&next) && before.has(next) {
                ports.insert(next);
            }
        }
    }
    let (old, new) = (before.components(), after.components());
    let mut size: HashMap<usize, usize> = HashMap::new();
    for component in new.values() {
        *size.entry(*component).or_default() += 1;
    }
    // The ports that hung together before, by the part of the old paths they
    // lay in, and where they lie now.
    let mut groups: BTreeMap<usize, Vec<Option<usize>>> = BTreeMap::new();
    for port in &ports {
        if let Some(was) = old.get(port) {
            groups.entry(*was).or_default().push(new.get(port).copied());
        }
    }
    let mut ways = BTreeMap::new();
    for (group, nows) in groups.iter().filter(|(_, nows)| nows.len() >= 2) {
        // Hang together: all in the largest part of the new paths they lie
        // in, but for pockets of fewer than `ISLAND` triangles.
        let pieces: BTreeSet<usize> = nows.iter().flatten().copied().collect();
        let main = pieces
            .iter()
            .max_by_key(|part| (size.get(part).copied().unwrap_or(0), **part))
            .copied();
        let whole = nows.iter().all(Option::is_some)
            && pieces
                .iter()
                .filter(|part| Some(**part) != main)
                .all(|part| size.get(part).copied().unwrap_or(0) < ISLAND);
        ways.insert(*group, whole);
    }
    ways
}

/// What the proofs of a place laid anew rest on: the old paths that were
/// given back (the cut triangles the relay put back because nothing new
/// covered them or because they carried a part of the paths to the rest).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Leaning {
    /// The doors and markers characters reach with the given-back triangles
    /// and not without them.
    pub(crate) doors: Vec<String>,
    /// The ways through the region that hang together with them and not
    /// without them.
    pub(crate) ways: u32,
}

impl Leaning {
    /// How many of the proofs rest on given-back triangles: the doors and
    /// markers, or, where none stands near (`doors_near` is false), the ways
    /// through.
    pub(crate) fn proofs(&self, doors_near: bool) -> u32 {
        if doors_near {
            u32::try_from(self.doors.len()).unwrap_or(u32::MAX)
        } else {
            self.ways
        }
    }
}

/// The meshes of `place` as the paths `built` leaves them.
fn shapes_after<'a>(
    near: &'a NearHidden,
    built: &'a Built,
    place: &Place,
) -> Vec<&'a NavmeshShape> {
    let mut shapes: Vec<&NavmeshShape> = Vec::new();
    for (index, shape) in near.navmeshes.iter().enumerate() {
        if !shape.used || &shape.place != place {
            continue;
        }
        let repaired = built
            .repair
            .navmeshes
            .iter()
            .find(|mesh| mesh.navmesh == index);
        shapes.push(repaired.map_or(shape, |mesh| &mesh.after));
    }
    shapes.extend(
        built
            .created
            .iter()
            .filter(|mesh| &mesh.shape.place == place)
            .map(|mesh| &mesh.shape),
    );
    shapes
}

/// Which of the proofs of `made` rest on given-back triangles: of the
/// destinations `chosen` (in `place`), those reached with them and not
/// without; and of the ways through the region, those kept with them and not
/// without. Each is found by asking again with the given-back triangles cut
/// out of the paths.
pub(crate) fn leaning(made: &Made, place: &Place, chosen: &[PlacedDestination]) -> Leaning {
    if made.built.restored.is_empty() {
        return Leaning::default();
    }
    let without = without_given_back(&made.built);
    let spots: Vec<[f64; 3]> = chosen
        .iter()
        .map(|destination| destination.position.map(f64::from))
        .collect();
    let mut doors = Vec::new();
    if !chosen.is_empty() {
        let with = spots_reached(
            shapes_after(&made.near, &made.built, place),
            &made.destinations,
            &spots,
        );
        let alone = spots_reached(
            shapes_after(&made.near, &without, place),
            &made.destinations,
            &spots,
        );
        for ((destination, with), alone) in chosen.iter().zip(&with).zip(&alone) {
            if *with == SpotState::Reached && *alone != SpotState::Reached {
                doors.push(
                    destination
                        .name
                        .clone()
                        .unwrap_or_else(|| format!("{:?}", destination.kind).to_lowercase()),
                );
            }
        }
    }
    let (with, alone) = (
        ways_between(&made.near, &made.built),
        ways_between(&made.near, &without),
    );
    let ways = with
        .iter()
        .filter(|(group, whole)| **whole && alone.get(group) != Some(&true))
        .count();
    Leaning {
        doors,
        ways: u32::try_from(ways).unwrap_or(u32::MAX),
    }
}

/// What proves that characters get onto the new paths: the doors and markers
/// reached (`reached` of `of`), or, where none stands near (`of` is 0), the
/// ways through the region when every one is kept, else nothing.
pub(crate) fn proof(reached: u32, of: u32, through: Through) -> (u32, u32) {
    if of > 0 {
        (reached, of)
    } else if through.kept == through.of {
        (through.kept, through.of)
    } else {
        (0, 0)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use mallet_analysis::navmesh_repair::{Built, PathsRepair, RepairedNavmesh};
    use mallet_core::facts::navmeshes::NearHidden;
    use mallet_core::facts::objects::Place;
    use mallet_game_bethesda::walkways::Around;

    use super::*;

    /// Three edges that lead nowhere.
    fn none() -> [Beyond; 3] {
        [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]
    }

    /// A strip of `count` triangles, each joined to the next, in one mesh.
    fn strip(count: u32) -> NavmeshShape {
        let mut edges = Vec::new();
        for number in 0..count {
            let back = number
                .checked_sub(1)
                .map_or(Beyond::Nothing, Beyond::Triangle);
            let forward = if number + 1 < count {
                Beyond::Triangle(number + 1)
            } else {
                Beyond::Nothing
            };
            edges.push([back, forward, Beyond::Nothing]);
        }
        NavmeshShape {
            id: RecordId::new("Skyrim.esm", 0x100),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: Place::Exterior {
                worldspace: RecordId::new("Skyrim.esm", 0x3C),
            },
            place_name: None,
            vertices: Vec::new(),
            triangles: (0..count).map(|_| [0, 0, 0]).collect(),
            edges,
            doors: Vec::new(),
        }
    }

    /// The strip of 40 with triangles 19 and 20 cut, and after it the
    /// triangles 40 and 41 laid, joined to 18 and 21 as `joined` says.
    fn made(joined: bool) -> Made {
        let mut after = strip(42);
        after.edges[19] = none();
        after.edges[20] = none();
        after.edges[39] = none();
        after.edges[39][0] = Beyond::Triangle(38);
        after.edges[18][1] = Beyond::Nothing;
        after.edges[21][0] = Beyond::Nothing;
        after.edges[40] = none();
        after.edges[41] = none();
        if joined {
            after.edges[18][1] = Beyond::Triangle(40);
            after.edges[40] = [Beyond::Triangle(18), Beyond::Triangle(41), Beyond::Nothing];
            after.edges[41] = [Beyond::Triangle(40), Beyond::Triangle(21), Beyond::Nothing];
            after.edges[21][0] = Beyond::Triangle(41);
        }
        let repair = PathsRepair {
            navmeshes: vec![RepairedNavmesh {
                navmesh: 0,
                after,
                removed: BTreeSet::from([19, 20]),
                added: vec![40, 41],
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            }],
            ..PathsRepair::default()
        };
        Made {
            near: NearHidden {
                navmeshes: vec![strip(40)],
                ground: Vec::new(),
            },
            destinations: Vec::new(),
            around: Around::default(),
            built: Built {
                repair,
                ..Built::default()
            },
        }
    }

    /// A strip of 60 with triangles 29 and 30 cut and 31 given back, and a
    /// new triangle (60) that joins 28 to 31 (`through_the_old_one`) or 28 to
    /// 32 past it.
    fn leaning_made(through_the_old_one: bool) -> Made {
        let mut after = strip(61);
        after.edges[29] = none();
        after.edges[30] = none();
        after.edges[28][1] = Beyond::Nothing;
        after.edges[31][0] = Beyond::Nothing;
        after.edges[60] = none();
        let far = if through_the_old_one { 31 } else { 32 };
        after.edges[60] = [Beyond::Triangle(28), Beyond::Triangle(far), Beyond::Nothing];
        after.edges[28][1] = Beyond::Triangle(60);
        after.edges[usize::try_from(far).unwrap_or(0)][0] = Beyond::Triangle(60);
        let repair = PathsRepair {
            navmeshes: vec![RepairedNavmesh {
                navmesh: 0,
                after,
                removed: BTreeSet::from([29, 30]),
                added: vec![60],
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            }],
            ..PathsRepair::default()
        };
        Made {
            near: NearHidden {
                navmeshes: vec![strip(60)],
                ground: Vec::new(),
            },
            destinations: Vec::new(),
            around: Around::default(),
            built: Built {
                repair,
                restored: BTreeSet::from([(0, 31)]),
                ..Built::default()
            },
        }
    }

    #[test]
    fn a_way_that_hangs_together_only_over_a_given_back_triangle_leans_on_it() {
        let made = leaning_made(true);
        let place = made.near.navmeshes[0].place.clone();
        assert_eq!(through_ways(&made), Through { kept: 1, of: 1 });
        let lean = leaning(&made, &place, &[]);
        assert_eq!(lean.ways, 1, "{lean:?}");
        assert_eq!(lean.proofs(false), 1);
        assert_eq!(lean.proofs(true), 0);
    }

    #[test]
    fn a_way_the_new_paths_carry_alone_leans_on_nothing() {
        let made = leaning_made(false);
        let place = made.near.navmeshes[0].place.clone();
        assert_eq!(through_ways(&made), Through { kept: 1, of: 1 });
        assert_eq!(leaning(&made, &place, &[]), Leaning::default());
    }

    #[test]
    fn paths_that_gave_nothing_back_lean_on_nothing() {
        let mut made = leaning_made(true);
        made.built.restored.clear();
        let place = made.near.navmeshes[0].place.clone();
        assert_eq!(leaning(&made, &place, &[]), Leaning::default());
    }

    #[test]
    fn a_way_the_new_paths_carry_too_is_kept() {
        assert_eq!(through_ways(&made(true)), Through { kept: 1, of: 1 });
    }

    #[test]
    fn a_way_the_new_paths_do_not_carry_is_not() {
        assert_eq!(through_ways(&made(false)), Through { kept: 0, of: 1 });
    }
}

#[cfg(test)]
mod proof_tests {
    use super::*;

    const KEPT: Through = Through { kept: 3, of: 3 };
    const BROKEN: Through = Through { kept: 2, of: 3 };

    #[test]
    fn doors_stand_in_front_of_the_ways() {
        assert_eq!(proof(2, 3, KEPT), (2, 3));
        assert_eq!(proof(0, 3, KEPT), (0, 3));
    }

    #[test]
    fn without_doors_kept_ways_prove_the_reach() {
        assert_eq!(proof(0, 0, KEPT), (3, 3));
        let rated = mallet_core::path_build::PathBuildQuality::rate(90, 95, 3, 3, 0);
        assert_eq!(rated.tier, mallet_core::path_build::PathQualityTier::Good);
    }

    #[test]
    fn without_doors_a_broken_way_proves_nothing() {
        assert_eq!(proof(0, 0, BROKEN), (0, 0));
        assert_eq!(proof(0, 0, Through::default()), (0, 0));
    }
}
