use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::objects::{Bounds, Place, PlacedObject};
use proptest::prelude::*;

use super::*;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

/// Squares of 100 units, two triangles each, along x from `start` at
/// height `z`, appended to `shape`; returns the numbers of the first
/// square's corners (nothing is returned). Each square: corners (west south, west north) and
/// (east south, east north).
fn add_strip(shape: &mut NavmeshShape, start: i32, count: i32, z: i32) {
    let first = u32::try_from(shape.vertices.len()).unwrap();
    for i in 0..=count {
        shape.vertices.push([start + i * 100, 0, z]);
        shape.vertices.push([start + i * 100, 100, z]);
    }
    for i in 0..count {
        let a = first + u32::try_from(i * 2).unwrap();
        shape.triangles.push([a, a + 2, a + 3]);
        shape.triangles.push([a, a + 3, a + 1]);
    }
}

fn empty(plugin: &str) -> NavmeshShape {
    NavmeshShape {
        id: id("skyrim.esm", 0x10),
        plugin: plugin.to_owned(),
        used: false,
        place: Place::Interior {
            cell: id("skyrim.esm", 0x20),
        },
        place_name: None,
        vertices: Vec::new(),
        triangles: Vec::new(),
        edges: Vec::new(),
        doors: Vec::new(),
    }
}

/// Edges joining triangles that share two corners, by position.
fn join(shape: &mut NavmeshShape) {
    let ends = |shape: &NavmeshShape, t: usize, e: usize| {
        let tri = shape.triangles[t];
        let mut side = [
            shape.vertices[tri[e] as usize],
            shape.vertices[tri[(e + 1) % 3] as usize],
        ];
        side.sort_unstable();
        side
    };
    let mut edges = Vec::new();
    for t in 0..shape.triangles.len() {
        let mut out = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
        for (e, slot) in out.iter_mut().enumerate() {
            let side = ends(shape, t, e);
            if let Some(other) = (0..shape.triangles.len())
                .find(|&o| o != t && (0..3).any(|oe| ends(shape, o, oe) == side))
            {
                *slot = Beyond::Triangle(u32::try_from(other).unwrap());
            }
        }
        edges.push(out);
    }
    shape.edges = edges;
}

/// The game's ground floor: four squares at height 0.
fn ground(plugin: &str) -> NavmeshShape {
    let mut shape = empty(plugin);
    add_strip(&mut shape, 0, 4, 0);
    join(&mut shape);
    shape
}

/// A mod's version: the ground floor and, beyond its east end, a ramp
/// and an upper floor of two squares 300 units up, reached from the
/// ground's last edge.
fn with_upper_floor(plugin: &str) -> NavmeshShape {
    let mut shape = empty(plugin);
    add_strip(&mut shape, 0, 4, 0);
    // The ramp: from x 400 (height 0) to x 600 (height 300).
    let base = u32::try_from(shape.vertices.len()).unwrap();
    shape.vertices.push([600, 0, 300]);
    shape.vertices.push([600, 100, 300]);
    // Corners 8 and 9 are the ground's east edge (x 400).
    shape.triangles.push([8, base, base + 1]);
    shape.triangles.push([8, base + 1, 9]);
    // The upper floor from x 600 to x 800, sharing the ramp's top edge.
    let top = u32::try_from(shape.vertices.len()).unwrap();
    shape.vertices.push([700, 0, 300]);
    shape.vertices.push([700, 100, 300]);
    shape.vertices.push([800, 0, 300]);
    shape.vertices.push([800, 100, 300]);
    shape.triangles.push([base, top, top + 1]);
    shape.triangles.push([base, top + 1, base + 1]);
    shape.triangles.push([top, top + 2, top + 3]);
    shape.triangles.push([top, top + 3, top + 1]);
    join(&mut shape);
    shape
}

fn graft_plain(
    winner: &NavmeshShape,
    loser: &NavmeshShape,
    known: &[&NavmeshShape],
) -> Result<Graft, (GraftRefusal, GraftCounts)> {
    graft(winner, loser, known, &[], &[], &[], &[])
}

#[test]
fn an_upper_floor_the_winner_lacks_is_grafted_after_its_own_triangles() {
    let game = ground("Skyrim.esm");
    // The winner adds a triangle north of the ground, the loser an upper
    // floor east of it.
    let mut winner = ground("Sewers.esp");
    let north = u32::try_from(winner.vertices.len()).unwrap();
    winner.vertices.push([50, 180, 0]);
    winner.triangles.push([1, 3, north]);
    join(&mut winner);
    winner.doors.push((8, id("sewers.esp", 0x900)));
    let mut loser = with_upper_floor("Palace.esp");
    loser.doors.push((13, id("palace.esp", 0x800)));

    let graft = graft_plain(&winner, &loser, &[&game]).unwrap();
    assert_eq!(graft.counts.same, 8);
    assert_eq!(graft.counts.grafted, 6);
    assert_eq!(graft.counts.overlapping, 0);
    // The winner's triangles keep their numbers and corners.
    let after = &graft.after;
    assert!(after.used);
    assert_eq!(after.triangles[..9], winner.triangles[..]);
    assert_eq!(after.triangles.len(), 15);
    // The ramp's corners on the ground are the winner's.
    assert_eq!(after.triangles[9][0], 8);
    // The seam is joined both ways: the ground's east triangle (6, whose
    // edge from corner 8 to 9... is the edge 2-3 of the square) leads onto
    // the ramp.
    assert_eq!(graft.counts.seams, 1);
    let seam_from = (0..9)
        .find(|t| after.edges[*t].contains(&Beyond::Triangle(10)))
        .unwrap();
    assert!(after.edges[10].contains(&Beyond::Triangle(u32::try_from(seam_from).unwrap())));
    // The upper floor's triangles lead onto each other in the new numbers.
    assert!(
        after.edges[11].contains(&Beyond::Triangle(12))
            || after.edges[11].contains(&Beyond::Triangle(9))
    );
    // The door goes with its triangle; the winner's stays.
    assert_eq!(graft.doors, vec![(13 - 8 + 9, 13, id("palace.esp", 0x800))]);
    assert!(after.doors.contains(&(8, id("sewers.esp", 0x900))));
    assert!(after.doors.contains(&(14, id("palace.esp", 0x800))));
    assert_eq!(graft.grafted.first(), Some(&(8, 9)));
}

#[test]
fn where_both_changed_the_same_place_nothing_is_grafted() {
    let game = ground("Skyrim.esm");
    let winner = game.clone();
    // The loser lays the last square with the other diagonal.
    let mut loser = ground("Palace.esp");
    loser.triangles[6] = [6, 8, 7];
    loser.triangles[7] = [8, 9, 7];
    join(&mut loser);
    let (reason, counts) = graft_plain(&winner, &loser, &[&game]).unwrap_err();
    assert_eq!(reason, GraftRefusal::Overlaps);
    assert_eq!(counts.overlapping, 2);
}

#[test]
fn an_upper_floor_less_than_a_character_above_overlaps() {
    let game = ground("Skyrim.esm");
    let mut loser = ground("Palace.esp");
    add_strip(&mut loser, 0, 1, 100);
    join(&mut loser);
    let (reason, _) = graft_plain(&game, &loser, &[&game]).unwrap_err();
    assert_eq!(reason, GraftRefusal::Overlaps);
    // Far enough above, it is the loser's own, but joins nothing.
    let mut loser = ground("Palace.esp");
    add_strip(&mut loser, 0, 1, 300);
    join(&mut loser);
    let (reason, counts) = graft_plain(&game, &loser, &[&game]).unwrap_err();
    assert_eq!(reason, GraftRefusal::NotJoined);
    assert_eq!(counts.cut_off, 2);
}

#[test]
fn what_the_winner_took_out_is_not_brought_back() {
    let game = with_upper_floor("Skyrim.esm");
    // The winner took the upper floor out; the loser only kept it.
    let mut winner = ground("Sewers.esp");
    join(&mut winner);
    let loser = with_upper_floor("Palace.esp");
    let (reason, counts) = graft_plain(&winner, &loser, &[&game]).unwrap_err();
    assert_eq!(reason, GraftRefusal::NothingOwn);
    assert_eq!(counts.taken_out, 6);
}

/// A box standing on the upper floor, added by another mod.
fn chest() -> (PlacedObject, Bounds) {
    (
        PlacedObject {
            id: id("other.esp", 0x801),
            plugin: "Other.esp".to_owned(),
            base: id("other.esp", 0x802),
            place: Place::Interior {
                cell: id("skyrim.esm", 0x20),
            },
            position: [750, 50, 300],
            rotation: [0; 3],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        },
        Bounds {
            min: [-60, -60, 0],
            max: [60, 60, 100],
        },
    )
}

#[test]
fn triangles_under_an_object_the_loser_did_not_know_are_left_out() {
    let game = ground("Skyrim.esm");
    let loser = with_upper_floor("Palace.esp");
    let (object, bounds) = chest();
    let objects = [Hidden {
        object: &object,
        mesh: None::<&ModelMesh>,
        bounds: Some(&bounds),
        kind: None,
    }];
    let grafted = graft(&game, &loser, &[&game], &[], &objects, &[], &[]).unwrap();
    assert!(grafted.counts.blocked >= 2, "{:?}", grafted.counts);
    assert!(grafted.counts.grafted < 6);
    // Over the whole floor, nothing is left.
    let (mut object, mut bounds) = chest();
    object.position = [600, 50, 0];
    bounds.min = [-400, -100, -10];
    bounds.max = [400, 200, 400];
    let objects = [Hidden {
        object: &object,
        mesh: None,
        bounds: Some(&bounds),
        kind: None,
    }];
    let (reason, _) = graft(&game, &loser, &[&game], &[], &objects, &[], &[]).unwrap_err();
    assert_eq!(reason, GraftRefusal::Blocked);
}

/// A neighbouring mesh east of the upper floor, at its height, made with
/// the loser's numbering: its first triangle leads onto the loser's
/// triangle 13 (the upper floor's east square) and back.
fn neighbour(links_back_to: u32) -> NavmeshShape {
    let mut shape = empty("Palace.esp");
    shape.id = id("skyrim.esm", 0x11);
    add_strip(&mut shape, 800, 1, 300);
    join(&mut shape);
    // Its west edge, from (800,0) to (800,100), is edge 2 of triangle 1
    // ([0, 3, 1]: corners 1 -> 0).
    shape.edges[1][2] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x10),
        triangle: links_back_to,
    };
    shape
}

#[test]
fn links_to_neighbours_follow_the_new_numbers() {
    let game = ground("Skyrim.esm");
    let mut loser = with_upper_floor("Palace.esp");
    // The loser's east square (triangle 12: [top, top+2, top+3]) leads onto
    // the neighbour across its east edge (edge 1, x 800).
    loser.edges[12][1] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x11),
        triangle: 1,
    };
    let next = neighbour(12);
    // The winner adds a triangle of its own: the grafted ones move up one.
    let mut winner = ground("Sewers.esp");
    let north = u32::try_from(winner.vertices.len()).unwrap();
    winner.vertices.push([50, 180, 0]);
    winner.triangles.push([1, 3, north]);
    join(&mut winner);
    let made = graft(&winner, &loser, &[&game], &[&next], &[], &[], &[]).unwrap();
    let new_number = made
        .grafted
        .iter()
        .find(|(from, _)| *from == 12)
        .map(|(_, to)| *to)
        .unwrap();
    assert_ne!(new_number, 12);
    assert_eq!(
        made.after.edges[new_number as usize][1],
        Beyond::Link {
            navmesh: id("skyrim.esm", 0x11),
            triangle: 1
        }
    );
    let changed = made.neighbours.first().unwrap();
    assert_eq!(changed.id, id("skyrim.esm", 0x11));
    assert!(changed.used);
    assert_eq!(
        changed.edges[1][2],
        Beyond::Link {
            navmesh: id("skyrim.esm", 0x10),
            triangle: new_number
        }
    );
    assert_eq!(changed.triangles, next.triangles);
}

#[test]
fn a_neighbour_link_into_a_triangle_both_share_is_renumbered() {
    // The winner numbers the ground's squares from the east; a neighbour
    // west of it was made with the loser's (the game's) numbering.
    let game = ground("Skyrim.esm");
    let mut winner = empty("Sewers.esp");
    add_strip(&mut winner, 0, 4, 0);
    winner.triangles.reverse();
    join(&mut winner);
    let loser = with_upper_floor("Palace.esp");
    let mut west = empty("Skyrim.esm");
    west.id = id("skyrim.esm", 0x12);
    add_strip(&mut west, -100, 1, 0);
    join(&mut west);
    // Its east edge (x 0) is edge 1 of triangle 0 ([0, 2, 3]: 2 -> 3);
    // in the game's numbering the ground's triangle 1 ([0, 3, 1]) has it.
    west.edges[0][1] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x10),
        triangle: 1,
    };
    let made = graft(&winner, &loser, &[&game], &[&west], &[], &[], &[]).unwrap();
    let changed = made
        .neighbours
        .iter()
        .find(|shape| shape.id == west.id)
        .unwrap();
    let Beyond::Link { triangle, .. } = changed.edges[0][1].clone() else {
        panic!("no link");
    };
    // Triangle 1 of the game is the winner's 6.
    assert_eq!(triangle, 6);
    assert_eq!(
        made.after.edges[6]
            .iter()
            .filter(|b| matches!(b, Beyond::Link { .. }))
            .count(),
        1
    );
}

#[test]
fn a_piece_with_a_door_is_kept_even_without_a_seam() {
    let game = ground("Skyrim.esm");
    let mut loser = ground("Palace.esp");
    add_strip(&mut loser, 0, 1, 300);
    join(&mut loser);
    loser.doors.push((8, id("palace.esp", 0x800)));
    let graft = graft_plain(&game, &loser, &[&game]).unwrap();
    assert_eq!(graft.counts.grafted, 2);
    assert_eq!(graft.doors, vec![(8, 8, id("palace.esp", 0x800))]);
}

#[test]
fn a_lost_door_on_a_shared_triangle_is_re_attached() {
    let game = ground("Skyrim.esm");
    let mut loser = with_upper_floor("Palace.esp");
    let door = id("palace.esp", 0x803);
    loser.doors.push((0, door.clone()));
    let made = graft(
        &game,
        &loser,
        &[&game],
        &[],
        &[],
        std::slice::from_ref(&door),
        &[],
    )
    .unwrap();
    assert!(made.doors.contains(&(0, 0, door.clone())));
    assert!(made.after.doors.contains(&(0, door)));
}

fn arbitrary_shape(plugin: &'static str) -> impl Strategy<Value = NavmeshShape> {
    (
        prop::collection::vec(prop::array::uniform3(-3i32..6), 0..10),
        prop::collection::vec(prop::array::uniform3(0u32..12), 0..10),
        prop::collection::vec(0u32..14, 0..30),
        prop::collection::vec((0u32..12, 0u32..3), 0..3),
    )
        .prop_map(move |(vertices, triangles, edges, doors)| {
            let mut shape = empty(plugin);
            shape.vertices = vertices
                .iter()
                .map(|v| v.map(|value| value * 100))
                .collect();
            shape.triangles = triangles;
            let mut numbers = edges.into_iter();
            shape.edges = shape
                .triangles
                .iter()
                .map(|_| {
                    [0; 3].map(|_| match numbers.next() {
                        Some(13) => Beyond::Link {
                            navmesh: id("skyrim.esm", 0x11),
                            triangle: 1,
                        },
                        Some(12) | None => Beyond::Nothing,
                        Some(number) => Beyond::Triangle(number),
                    })
                })
                .collect();
            shape.doors = doors
                .iter()
                .map(|(triangle, door)| (*triangle, id("palace.esp", 0x800 + door)))
                .collect();
            shape
        })
}

proptest! {
    #[test]
    fn never_panics_and_keeps_the_winners_numbers(
        game in arbitrary_shape("Skyrim.esm"),
        winner in arbitrary_shape("Sewers.esp"),
        loser in arbitrary_shape("Palace.esp"),
        mut next in arbitrary_shape("Skyrim.esm"),
    ) {
        next.id = id("skyrim.esm", 0x11);
        if let Ok(graft) = graft(&winner, &loser, &[&game], &[&next], &[], &[], &[]) {
            let after = &graft.after;
            let cut_from: std::collections::BTreeSet<u32> = graft.cut.iter().map(|(_, from)| *from).collect();
            for (index, triangle) in winner.triangles.iter().enumerate() {
                if !cut_from.contains(&u32::try_from(index).unwrap()) {
                    prop_assert_eq!(after.triangles[index], *triangle);
                }
            }
            prop_assert_eq!(&after.vertices[..winner.vertices.len()], &winner.vertices[..]);
            prop_assert_eq!(after.edges.len(), after.triangles.len());
            for triangle in after.triangles.iter().skip(winner.triangles.len()).chain(cut_from.iter().map(|t| &after.triangles[*t as usize])) {
                for corner in triangle {
                    prop_assert!((*corner as usize) < after.vertices.len());
                }
            }
            for (number, _, _) in &graft.doors {
                prop_assert!((*number as usize) < after.triangles.len());
            }
            for shape in &graft.neighbours {
                prop_assert_eq!(&shape.triangles, &next.triangles);
            }
        }
    }
}

/// The winner's ground floor with its east square in three triangles, so
/// that its east border has a corner in the middle (number 10, at y 50).
fn ground_with_middle_corner() -> NavmeshShape {
    let mut shape = empty("Sewers.esp");
    add_strip(&mut shape, 0, 4, 0);
    shape.triangles.truncate(6);
    shape.vertices.push([400, 50, 0]);
    shape.triangles.push([6, 8, 10]);
    shape.triangles.push([6, 10, 7]);
    shape.triangles.push([7, 10, 9]);
    join(&mut shape);
    shape
}

/// A mod that laid the whole ground floor again, five units further east,
/// and a ramp and an upper floor beyond it: its border never shares a
/// corner with the winner's.
fn shifted_with_upper_floor() -> NavmeshShape {
    let mut shape = with_upper_floor("Palace.esp");
    for vertex in shape.vertices.iter_mut().take(10) {
        vertex[0] += 5;
    }
    shape
}

#[test]
fn a_border_without_shared_corners_is_joined_by_moving_corners_and_a_fan() {
    let game = ground("Skyrim.esm");
    let winner = ground_with_middle_corner();
    let loser = shifted_with_upper_floor();
    let made = graft(&winner, &loser, &[&game], &[], &[], &[], &[]).unwrap();
    assert_eq!(made.counts.overlapping, 8);
    assert_eq!(made.counts.snapped, 2);
    // The ramp's triangle along the border is split in two.
    assert_eq!(made.counts.grafted, 7);
    assert_eq!(made.counts.seams, 2);
    let after = &made.after;
    // Both of the winner's border edges lead onto the graft now, and back.
    for theirs in [6usize, 8] {
        let Some(Beyond::Triangle(ours)) = after.edges[theirs]
            .iter()
            .find(|beyond| matches!(beyond, Beyond::Triangle(n) if *n >= 9))
            .cloned()
        else {
            panic!("triangle {theirs} not joined: {:?}", after.edges[theirs]);
        };
        assert!(
            after.edges[ours as usize].contains(&Beyond::Triangle(u32::try_from(theirs).unwrap()))
        );
    }
    // The moved corners are the winner's; no grafted corner sits at x 405.
    assert!(
        after.vertices[winner.vertices.len()..]
            .iter()
            .all(|v| v[0] != 405)
    );
    // Every edge between grafted triangles leads back.
    for (index, edges) in after.edges.iter().enumerate().skip(winner.triangles.len()) {
        for beyond in edges {
            if let Beyond::Triangle(other) = beyond {
                assert!(
                    after.edges[*other as usize]
                        .contains(&Beyond::Triangle(u32::try_from(index).unwrap())),
                    "{index} -> {other}"
                );
            }
        }
    }
}

#[test]
fn a_gap_between_the_borders_is_filled_where_the_loser_had_paths() {
    let game = ground("Skyrim.esm");
    let winner = ground_with_middle_corner();
    let mut loser = with_upper_floor("Palace.esp");
    for vertex in loser.vertices.iter_mut().take(10) {
        vertex[0] += 60;
    }
    let made = graft(&winner, &loser, &[&game], &[], &[], &[], &[]).unwrap();
    assert!(made.counts.filled >= 2, "{:?}", made.counts);
    assert!(made.counts.seams >= 2, "{:?}", made.counts);
    // Every new edge that leads somewhere in this mesh leads back.
    let after = &made.after;
    for (index, edges) in after.edges.iter().enumerate() {
        for beyond in edges {
            if let Beyond::Triangle(other) = beyond {
                assert!(
                    after.edges[*other as usize]
                        .contains(&Beyond::Triangle(u32::try_from(index).unwrap())),
                    "{index} -> {other}"
                );
            }
        }
    }
}

#[test]
fn a_gap_where_the_loser_had_no_paths_is_not_filled() {
    let game = ground("Skyrim.esm");
    let winner = ground_with_middle_corner();
    // The ramp starts 60 units east of the ground floor, over nothing.
    let mut loser = with_upper_floor("Palace.esp");
    for vertex in loser.vertices.iter_mut().skip(10) {
        vertex[0] += 60;
    }
    let foot = u32::try_from(loser.vertices.len()).unwrap();
    loser.vertices.push([460, 0, 0]);
    loser.vertices.push([460, 100, 0]);
    loser.triangles[8][0] = foot;
    loser.triangles[9] = [foot, loser.triangles[9][1], foot + 1];
    join(&mut loser);
    loser.edges[9][2] = Beyond::Triangle(7);
    let (reason, counts) = graft(&winner, &loser, &[&game], &[], &[], &[], &[]).unwrap_err();
    assert_eq!(reason, GraftRefusal::NotJoined, "{counts:?}");
}

/// One square room of 400 units, two triangles; its east wall is one long
/// edge.
fn hall(plugin: &str) -> NavmeshShape {
    let mut shape = empty(plugin);
    shape.vertices = vec![[0, 0, 0], [400, 0, 0], [400, 400, 0], [0, 400, 0]];
    shape.triangles = vec![[0, 1, 2], [0, 2, 3]];
    join(&mut shape);
    shape
}

#[test]
fn a_seam_along_one_long_edge_splits_it() {
    let game = hall("Skyrim.esm");
    let winner = hall("Sewers.esp");
    // The loser laid the hall with the other diagonal and opened its east
    // wall between y 100 and 300 onto a room beyond, five units off.
    let mut loser = empty("Palace.esp");
    loser.vertices = vec![
        [0, 0, 0],
        [405, 0, 0],
        [405, 400, 0],
        [0, 400, 0],
        [405, 100, 0],
        [405, 300, 0],
        [700, 100, 0],
        [700, 300, 0],
    ];
    loser.triangles = vec![
        [0, 1, 4],
        [0, 4, 3],
        [3, 4, 5],
        [3, 5, 2],
        [4, 6, 7],
        [4, 7, 5],
    ];
    join(&mut loser);
    let made = graft(&winner, &loser, &[&game], &[], &[], &[], &[]).unwrap();
    assert_eq!(made.counts.split, 1, "{:?}", made.counts);
    assert_eq!(made.counts.grafted, 2);
    assert_eq!(made.cut.len(), 2);
    assert!(made.counts.seams >= 1);
    let after = &made.after;
    // The split triangle keeps its number and both sides lead back.
    for (index, edges) in after.edges.iter().enumerate() {
        for beyond in edges {
            if let Beyond::Triangle(other) = beyond {
                assert!(
                    after.edges[*other as usize]
                        .contains(&Beyond::Triangle(u32::try_from(index).unwrap())),
                    "{index} -> {other}"
                );
            }
        }
    }
    // The new corners lie on the old edge.
    assert!(after.vertices[4..].iter().take(2).all(|v| v[0] == 400));
}

/// A floor that rises with `slope` units per unit north (z = slope × y):
/// the winner's paths end in a notched border, and the loser's go on north
/// of it, up a ramp, from a seam a little north of that border. Seen from
/// above, as in Windhelm's palace: the seam's west end lies 28 units from
/// the border corner at (0, 0), its east end 138.5 units from that corner
/// and 139.2 from the one at (242, −58) across from it. The loser's paths
/// below the seam lie over the winner's (it laid the place again).
fn notched(slope: i32) -> (NavmeshShape, NavmeshShape) {
    let at = |x: i32, y: i32| [x, y, slope * y];
    let mut winner = empty("Sewers.esp");
    // Border corners 0 to 4 from west to east, then the floor's south
    // corners 5 and 6.
    winner.vertices = vec![
        at(-50, 8),
        at(0, 0),
        at(3, -73),
        at(242, -58),
        at(300, -90),
        at(-50, -300),
        at(300, -300),
    ];
    winner.triangles = vec![[0, 5, 1], [1, 5, 2], [2, 5, 6], [2, 6, 3], [3, 6, 4]];
    join(&mut winner);
    let mut loser = empty("Palace.esp");
    // The seam's ends (0, 1), the ramp's top (2, 3), and the floor below
    // the seam, laid again over the winner's.
    loser.vertices = vec![
        at(-18, 22),
        at(135, 31),
        at(-18, 150),
        at(135, 150),
        at(-23, -123),
        at(106, -119),
        at(211, -116),
        at(320, -120),
        at(320, 31),
        at(-60, 22),
        at(-60, -123),
    ];
    loser.triangles = vec![
        // Its own ramp, beyond the seam from 0 to 1.
        [0, 1, 3],
        [0, 3, 2],
        // Below the seam.
        [1, 0, 5],
        [0, 4, 5],
        [5, 6, 1],
        [1, 6, 8],
        [6, 7, 8],
        [9, 10, 4],
        [9, 4, 0],
    ];
    join(&mut loser);
    (winner, loser)
}

/// Whether the winner's border edges from (0, 0) east to (242, −58) all
/// lead onto grafted triangles, and those back.
fn notch_closed(made: &Graft, winner: &NavmeshShape) -> bool {
    let after = &made.after;
    let first = u32::try_from(winner.triangles.len()).unwrap();
    // Edge 1 -> 2 of triangle 1 ([1, 5, 2]: edge 2 runs 2 -> 1) and edge
    // 2 -> 3 of triangle 3 ([2, 6, 3]: edge 2 runs 3 -> 2).
    [(1usize, 2usize), (3, 2)].iter().all(|(theirs, edge)| {
        matches!(after.edges[*theirs][*edge], Beyond::Triangle(ours)
            if ours >= first
                && after.edges[ours as usize]
                    .contains(&Beyond::Triangle(u32::try_from(*theirs).unwrap())))
    })
}

#[test]
fn a_gap_whose_ends_are_nearest_one_corner_is_filled_across_its_whole_length() {
    let (winner, loser) = notched(0);
    let made = graft(&winner, &loser, &[], &[], &[], &[], &[]).unwrap();
    assert!(made.counts.filled >= 3, "{:?}", made.counts);
    assert!(notch_closed(&made, &winner), "{:?}", made.after.edges);
}

#[test]
fn a_gap_on_a_slope_is_filled_where_the_loser_had_paths() {
    // At 45 degrees the border lies more than 64 units below the seam's
    // east end, but on the loser's floor.
    let (winner, loser) = notched(1);
    let made = graft(&winner, &loser, &[], &[], &[], &[], &[]).unwrap();
    assert!(made.counts.filled >= 3, "{:?}", made.counts);
    assert!(notch_closed(&made, &winner), "{:?}", made.after.edges);
    // Every grafted corner lies on the slope.
    for vertex in &made.after.vertices {
        assert_eq!(vertex[2], vertex[1]);
    }
}

#[test]
fn a_gap_over_nothing_the_loser_laid_on_a_slope_is_not_filled() {
    // The same slope, but the loser had no paths below the seam: its ramp
    // only reaches it through a door.
    let (winner, mut loser) = notched(1);
    loser.triangles.truncate(2);
    join(&mut loser);
    loser.edges[0][0] = Beyond::Triangle(7);
    loser.doors.push((1, id("palace.esp", 0x800)));
    let made = graft(&winner, &loser, &[], &[], &[], &[], &[]).unwrap();
    assert_eq!(made.counts.filled, 0, "{:?}", made.counts);
}

#[test]
fn a_floor_both_share_below_the_seam_is_not_where_the_gap_runs_to() {
    // A floor 300 units down, in both versions, whose corner lies nearer
    // the seam's east end than the border across from it.
    let (mut winner, mut loser) = notched(0);
    for shape in [&mut winner, &mut loser] {
        let first = u32::try_from(shape.vertices.len()).unwrap();
        shape
            .vertices
            .extend([[150, -60, -300], [100, -200, -300], [250, -200, -300]]);
        shape.triangles.push([first, first + 1, first + 2]);
        join(shape);
    }
    let made = graft(&winner, &loser, &[], &[], &[], &[], &[]).unwrap();
    assert!(notch_closed(&made, &winner), "{:?}", made.after.edges);
    // No grafted triangle reaches down to it.
    let first = winner.triangles.len();
    for triangle in &made.after.triangles[first..] {
        for corner in triangle {
            assert!(made.after.vertices[*corner as usize][2] > -100);
        }
    }
}

/// As [`notched`] on level ground, but the winner's ground south of
/// (0, 0) falls away, 6 units for every 5 south, from the yard the loser
/// levelled: its border corners there are more than 64 units below the
/// seam, at less than 45 degrees from it, and its own slope carried on
/// comes up to the yard.
fn levelled() -> (NavmeshShape, NavmeshShape) {
    let (mut winner, loser) = notched(0);
    for vertex in winner.vertices.iter_mut().skip(2) {
        vertex[2] = vertex[1] * 6 / 5;
    }
    (winner, loser)
}

/// As [`levelled`], but the winner's ground south of (0, 0) lies level,
/// 90 units below the yard: at the foot of a drop, a retaining wall or a
/// terrain step, not on a slope.
fn below_a_ledge() -> (NavmeshShape, NavmeshShape) {
    let (mut winner, loser) = notched(0);
    for vertex in winner.vertices.iter_mut().skip(2) {
        vertex[2] = -90;
    }
    (winner, loser)
}

#[test]
fn no_ramp_is_laid_down_a_ledge() {
    let (winner, loser) = below_a_ledge();
    let closed = graft(&winner, &loser, &[], &[], &[], &[], &[])
        .is_ok_and(|made| notch_closed(&made, &winner));
    assert!(!closed);
}

/// An upright wall without a top, one side of it seen from above from
/// `from` to `to`, from height `low` to `high`, placed by `plugin`.
fn wall(
    plugin: &str,
    from: [i32; 2],
    to: [i32; 2],
    low: i32,
    high: i32,
) -> (PlacedObject, ModelMesh) {
    let (object, _) = chest();
    let object = PlacedObject {
        plugin: plugin.to_owned(),
        position: [0, 0, 0],
        ..object
    };
    let mesh = ModelMesh {
        points: vec![
            [from[0], from[1], low],
            [to[0], to[1], low],
            [to[0], to[1], high],
            [from[0], from[1], high],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        collision: None,
    };
    (object, mesh)
}

#[test]
fn a_gap_down_to_lower_ground_is_filled_no_steeper_than_characters_walk() {
    let (winner, loser) = levelled();
    let made = graft(&winner, &loser, &[], &[], &[], &[], &[]).unwrap();
    assert!(made.counts.filled >= 3, "{:?}", made.counts);
    assert!(notch_closed(&made, &winner), "{:?}", made.after.edges);
}

#[test]
fn a_gap_is_not_filled_through_a_wall() {
    // A retaining wall along the yard's edge, between the seam and the
    // winner's lower ground: its top lies below a character's knee on the
    // yard, so the loser's own paths do not run through it.
    let (winner, loser) = levelled();
    let (object, mesh) = wall("Palace.esp", [20, -45], [230, -45], -90, 20);
    let own = [Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    }];
    let closed = graft(&winner, &loser, &[], &[], &[], &[], &own)
        .is_ok_and(|made| notch_closed(&made, &winner));
    assert!(!closed);
    // Another mod's wall in the same place stops it as well.
    let others = [Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    }];
    let closed = graft(&winner, &loser, &[], &[], &others, &[], &[])
        .is_ok_and(|made| notch_closed(&made, &winner));
    assert!(!closed);
}

#[test]
fn an_object_the_losers_paths_run_through_is_no_wall_to_a_gap() {
    // The same wall, but reaching up through the loser's yard as well:
    // its paths cross it, so its model is not what stops anybody there.
    let (winner, loser) = levelled();
    let (object, mesh) = wall("Palace.esp", [20, -45], [230, -45], -90, 200);
    let own = [Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    }];
    let made = graft(&winner, &loser, &[], &[], &[], &[], &own).unwrap();
    assert!(notch_closed(&made, &winner), "{:?}", made.counts);
}

#[test]
fn an_object_the_losers_paths_run_through_elsewhere_is_still_a_wall_here() {
    // A low retaining wall along the yard's edge in pieces of 20 units,
    // and, in the same model, a tall post far east of the gap that the
    // loser's paths run through. Only the post's part of the model is no
    // wall; the gap across the low wall stays open.
    let (winner, loser) = levelled();
    let (object, _) = wall("Palace.esp", [20, -45], [40, -45], -90, 20);
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    let mut quad = |from: [i32; 2], to: [i32; 2], low: i32, high: i32| {
        let first = u32::try_from(points.len()).unwrap();
        points.extend([
            [from[0], from[1], low],
            [to[0], to[1], low],
            [to[0], to[1], high],
            [from[0], from[1], high],
        ]);
        triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    };
    for x in (20..230).step_by(20) {
        quad([x, -45], [x + 20, -45], -90, 20);
    }
    quad([300, -45], [310, -45], -90, 200);
    let mesh = ModelMesh {
        points,
        triangles,
        collision: None,
    };
    let own = [Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    }];
    let closed = graft(&winner, &loser, &[], &[], &[], &[], &own)
        .is_ok_and(|made| notch_closed(&made, &winner));
    assert!(!closed);
}

#[test]
fn a_thin_wall_of_another_mod_leaves_out_the_triangles_it_runs_through() {
    let game = ground("Skyrim.esm");
    let loser = with_upper_floor("Palace.esp");
    // Across the upper floor's east square, ten units from its middle line,
    // with no top: no point of the paths lies under it.
    let (object, mesh) = wall("Other.esp", [737, -50], [737, 150], 280, 500);
    let hidden = Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    };
    let surface = Surface::of(&hidden).unwrap();
    let square = [
        [700.0, 0.0, 300.0],
        [800.0, 0.0, 300.0],
        [800.0, 100.0, 300.0],
    ];
    assert!(!surface.blocks_any(square));
    assert!(surface.crosses(square));
    let made = graft(&game, &loser, &[&game], &[], &[hidden], &[], &[]).unwrap();
    assert!(made.counts.blocked >= 2, "{:?}", made.counts);
}

#[test]
fn ground_a_beam_overhead_and_a_wall_beside_do_not_cross() {
    let triangle = [[0.0, 0.0, 0.0], [200.0, 0.0, 0.0], [0.0, 200.0, 0.0]];
    let surface_of = |object: &PlacedObject, mesh: &ModelMesh| {
        Surface::of(&Hidden {
            object,
            mesh: Some(mesh),
            bounds: None,
            kind: None,
        })
        .unwrap()
    };
    // A wall across it at a character's height.
    let (object, mesh) = wall("Other.esp", [50, -50], [50, 250], -20, 150);
    assert!(surface_of(&object, &mesh).crosses(triangle));
    // The same wall above a character's head.
    let (object, mesh) = wall("Other.esp", [50, -50], [50, 250], 150, 300);
    assert!(!surface_of(&object, &mesh).crosses(triangle));
    // Along its edge, outside it.
    let (object, mesh) = wall("Other.esp", [-2, -50], [-2, 250], -20, 150);
    assert!(!surface_of(&object, &mesh).crosses(triangle));
    // A slope rising across it, as ground or a road ramp does: not steep.
    let (object, _) = chest();
    let object = PlacedObject {
        position: [0, 0, 0],
        ..object
    };
    let ramp = ModelMesh {
        points: vec![
            [-50, -50, -50],
            [250, -50, 150],
            [250, 250, 150],
            [-50, 250, -50],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        collision: None,
    };
    assert!(!surface_of(&object, &ramp).crosses(triangle));
}

#[test]
fn a_very_wide_triangle_is_asked_every_time() {
    // 40,000 units across: more squares than a triangle is sorted into.
    let wide: [Point; 3] = [[0.0, 0.0, 0.0], [40_000.0, 0.0, 0.0], [0.0, 40_000.0, 0.0]];
    let small: [Point; 3] = [
        [9_000.0, 9_000.0, 10.0],
        [9_100.0, 9_000.0, 10.0],
        [9_000.0, 9_100.0, 10.0],
    ];
    let beside: [Point; 3] = [
        [39_000.0, 39_000.0, 10.0],
        [39_100.0, 39_000.0, 10.0],
        [39_000.0, 39_100.0, 10.0],
    ];
    let mut buckets = Buckets::default();
    buckets.add(wide);
    assert_eq!(buckets.wide(), 1);
    assert!(buckets.overlaps(&small));
    assert!(!buckets.overlaps(&beside));
    assert!(buckets.under([9_050.0, 9_020.0, 10.0], 64.0));
    assert!(!buckets.under([39_050.0, 39_020.0, 10.0], 64.0));

    // The other way round: small ones sorted, the wide one asking.
    let mut buckets = Buckets::default();
    buckets.add(small);
    assert_eq!(buckets.wide(), 0);
    assert!(buckets.overlaps(&wide));
    let far: [Point; 3] = wide.map(|[x, y, z]| [x + 50_000.0, y, z]);
    assert!(!buckets.overlaps(&far));
}
