#![allow(clippy::assert_is_empty)]

use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::GroundCell;
use mallet_core::facts::objects::{Bounds, PlacedObject};
use mallet_core::reach::DestinationKind;
use proptest::prelude::*;

use super::*;
use crate::navmesh_audit::AnchorKind;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

fn world() -> RecordId {
    id("skyrim.esm", 0x3C)
}

/// A land of flat ground at `height` in cell 0,0, the bed of a lake 500 units
/// deep: nobody walks on it, so the paths under it serve no ground above them.
fn land(height: i32) -> GroundCell {
    GroundCell {
        water: Some(height + 500),
        ..dry_land(height)
    }
}

/// A land of flat dry ground at `height` in cell 0,0.
fn dry_land(height: i32) -> GroundCell {
    GroundCell {
        worldspace: world(),
        x: 0,
        y: 0,
        heights: vec![height; 33 * 33],
        water: None,
    }
}

/// The meshes under flat dry ground at height 0.
fn dry(shapes: Vec<NavmeshShape>) -> NearHidden {
    NearHidden {
        navmeshes: shapes,
        ground: vec![dry_land(0)],
    }
}

/// A mesh of `squares` squares of 100 units along x from `start` at height
/// `z`, two triangles each, the triangles leading onto each other.
fn strip(number: u32, start: i32, squares: i32, z: i32) -> NavmeshShape {
    let mut shape = NavmeshShape {
        id: id("skyrim.esm", number),
        plugin: "Skyrim.esm".to_owned(),
        used: true,
        place: Place::Exterior {
            worldspace: world(),
        },
        place_name: Some("Tamriel 0,0".to_owned()),
        vertices: Vec::new(),
        triangles: Vec::new(),
        edges: Vec::new(),
        doors: Vec::new(),
    };
    for i in 0..=squares {
        shape.vertices.push([start + i * 100, 100, z]);
        shape.vertices.push([start + i * 100, 200, z]);
    }
    for i in 0..squares {
        let a = u32::try_from(i * 2).unwrap_or_default();
        shape.triangles.push([a, a + 2, a + 3]);
        shape.triangles.push([a, a + 3, a + 1]);
    }
    // Each triangle leads onto the one beside it in the strip.
    let count = shape.triangles.len();
    for index in 0..count {
        let before = index
            .checked_sub(1)
            .map(|n| Beyond::Triangle(u32::try_from(n).unwrap_or_default()));
        let after = (index + 1 < count)
            .then(|| Beyond::Triangle(u32::try_from(index + 1).unwrap_or_default()));
        shape.edges.push([
            before.unwrap_or(Beyond::Nothing),
            after.unwrap_or(Beyond::Nothing),
            Beyond::Nothing,
        ]);
    }
    shape
}

fn near(shapes: Vec<NavmeshShape>, height: i32) -> NearHidden {
    NearHidden {
        navmeshes: shapes,
        ground: vec![land(height)],
    }
}

fn nothing() -> Protection<'static> {
    Protection::default()
}

fn object_box(position: [i32; 3], min: [i32; 3], max: [i32; 3]) -> (PlacedObject, Bounds) {
    (
        PlacedObject {
            id: id("rocks.esp", 0x800),
            plugin: "Rocks.esp".to_owned(),
            base: id("rocks.esp", 0x801),
            place: Place::Exterior {
                worldspace: world(),
            },
            position,
            rotation: [0; 3],
            scale: 1000,
            persistent: false,
            large: false,
            moved: None,
        },
        Bounds { min, max },
    )
}

#[test]
fn a_path_far_under_the_land_is_buried() {
    let found = buried(&near(vec![strip(0x10, 0, 2, -200)], 0), 0, &[], &nothing());
    assert_eq!(found.triangles, 4);
    assert_eq!(found.buried, 4);
    assert_eq!(found.candidates, vec![0, 1, 2, 3]);
}

#[test]
fn a_path_hanging_a_little_in_the_ground_is_normal() {
    // Bethesda's own paths hang 16 to 64 units in the ground.
    for depth in [-10, -40, -64] {
        let found = buried(&near(vec![strip(0x10, 0, 2, depth)], 0), 0, &[], &nothing());
        assert_eq!(found.buried, 0, "depth {depth}");
        assert!(found.candidates.is_empty());
    }
    let found = buried(&near(vec![strip(0x10, 0, 2, -66)], 0), 0, &[], &nothing());
    assert_eq!(found.buried, 4);
}

#[test]
fn an_object_that_carries_the_paths_keeps_them() {
    // A rock whose top is the floor the paths lie on, far under the land.
    let (object, bounds) = object_box([100, 150, -300], [-200, -100, 0], [200, 100, 100]);
    let hidden = [Hidden {
        object: &object,
        mesh: None::<&ModelMesh>,
        bounds: Some(&bounds),
        kind: None,
    }];
    let found = buried(
        &near(vec![strip(0x10, 0, 2, -200)], 0),
        0,
        &hidden,
        &nothing(),
    );
    assert_eq!(found.buried, 4);
    assert_eq!(found.carried, 4);
    assert!(found.candidates.is_empty());
}

#[test]
fn doors_places_and_links_protect_their_triangles() {
    let mut shape = strip(0x10, 0, 6, -200);
    // A door on triangle 0, a link on triangle 11 to another mesh, and a
    // place characters walk to near triangle 6.
    shape.doors.push((0, id("house.esp", 0x900)));
    shape.edges[11][2] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x11),
        triangle: 3,
    };
    let points = [[350.0, 150.0, 0.0]];
    let found = buried(
        &near(vec![shape], 0),
        0,
        &[],
        &Protection {
            points: &points,
            anchors: &[],
        },
    );
    assert_eq!(found.buried, 12);
    // The door's own triangle and what lies within 128 units of it, the
    // linked one, and everything within 256 of the place at x 350.
    assert!(!found.candidates.contains(&0));
    assert!(!found.candidates.contains(&11));
    assert!(!found.candidates.contains(&6));
    assert!(found.protected >= 6, "{found:?}");
    assert_eq!(found.candidates.len() + found.protected, 12);
}

#[test]
fn a_triangle_another_mesh_leads_onto_is_protected() {
    let one = strip(0x10, 0, 1, -200);
    let mut other = strip(0x11, 100, 1, -200);
    other.edges[0][2] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x10),
        triangle: 1,
    };
    let found = buried(&near(vec![one, other], 0), 0, &[], &nothing());
    assert_eq!(found.buried, 2);
    assert_eq!(found.candidates, vec![0]);
    assert_eq!(found.protected, 1);
}

#[test]
fn an_interior_or_unread_land_is_not_judged() {
    let mut inside = strip(0x10, 0, 1, -200);
    inside.place = Place::Interior {
        cell: id("skyrim.esm", 0x20),
    };
    let found = buried(&near(vec![inside], 0), 0, &[], &nothing());
    assert_eq!(found.buried, 0);
    // The land of the cell was not read.
    let unread = NearHidden {
        navmeshes: vec![strip(0x10, 0, 1, -200)],
        ground: Vec::new(),
    };
    let found = buried(&unread, 0, &[], &nothing());
    assert_eq!(found.not_judged, 2);
    assert!(found.candidates.is_empty());
}

/// A place characters walk to, at `position`.
fn furniture(local_id: u32, position: [i32; 3]) -> PlacedDestination {
    PlacedDestination {
        id: id("skyrim.esm", local_id),
        plugin: "Skyrim.esm".to_owned(),
        kind: DestinationKind::Furniture,
        name: None,
        spoken: false,
        place: Place::Exterior {
            worldspace: world(),
        },
        position,
        leads_to: None,
    }
}

#[test]
fn a_cut_that_costs_a_place_is_not_made() {
    // The main net on the ground, a buried bridge from it to a buried
    // yard with a bench, and a buried island of its own.
    let mut ground_net = strip(0x10, 0, 6, 0);
    // One mesh: squares 0..6 on the ground; triangles 12.. buried and
    // joined at triangle 11.
    let first = u32::try_from(ground_net.vertices.len()).unwrap_or_default();
    for i in 0..=2i32 {
        ground_net.vertices.push([600 + i * 100, 100, -200]);
        ground_net.vertices.push([600 + i * 100, 200, -200]);
    }
    // A buried square east of the ground net, joined to its last triangle.
    for i in 0..2u32 {
        let a = first + i * 2;
        ground_net.triangles.push([a, a + 2, a + 3]);
        ground_net.triangles.push([a, a + 3, a + 1]);
    }
    // Triangles 12..16 lead onto each other; 12 onto the ground net's 11.
    ground_net
        .edges
        .push([Beyond::Triangle(11), Beyond::Triangle(13), Beyond::Nothing]);
    ground_net
        .edges
        .push([Beyond::Triangle(12), Beyond::Triangle(14), Beyond::Nothing]);
    ground_net
        .edges
        .push([Beyond::Triangle(13), Beyond::Triangle(15), Beyond::Nothing]);
    ground_net
        .edges
        .push([Beyond::Triangle(14), Beyond::Nothing, Beyond::Nothing]);
    ground_net.edges[11][1] = Beyond::Triangle(12);
    // A separate buried island far to the south-east, no way leads there.
    let island = u32::try_from(ground_net.vertices.len()).unwrap_or_default();
    ground_net.vertices.push([2000, 100, -200]);
    ground_net.vertices.push([2100, 100, -200]);
    ground_net.vertices.push([2100, 200, -200]);
    ground_net.triangles.push([island, island + 1, island + 2]);
    ground_net
        .edges
        .push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
    let used = vec![ground_net];
    // A bench on the buried yard, and one on the buried island.
    let destinations = [
        furniture(0x900, [850, 150, -200]),
        furniture(0x901, [2050, 130, -200]),
    ];

    let candidates: Vec<u32> = vec![12, 13, 14, 15, 16];
    let Dissolvable {
        taken,
        needed,
        unproved,
    } = dissolvable(&used, &used[0].id, &candidates, &destinations);
    assert_eq!(unproved, 0);
    // The bridge to the bench is needed; the island is nothing anybody
    // reaches (the bench on it is already cut off) and may go.
    assert!(taken.contains(&16), "{taken:?}");
    assert!(!taken.contains(&12), "{taken:?}");
    assert!(needed >= 4, "{needed}");
    // Without a place on the yard nothing is lost by dissolving it all.
    let found = dissolvable(&used, &used[0].id, &candidates, &[]);
    assert_eq!(found.taken, candidates);
    assert_eq!((found.needed, found.unproved), (0, 0));
}

#[test]
fn groups_follow_the_edges() {
    let shape = strip(0x10, 0, 4, 0);
    assert_eq!(
        groups(&shape, &[0, 1, 2, 5, 6]),
        vec![vec![0, 1, 2], vec![5, 6]]
    );
    assert!(groups(&shape, &[]).is_empty());
}

#[test]
fn a_mesh_that_is_not_among_the_paths_read_is_never_approved() {
    let used = vec![strip(0x10, 0, 3, 0)];
    let unknown = id("made-up.esp", 0x77);
    // Nothing can be cut out of a mesh that is not there, and paths left as
    // they were prove nothing.
    assert_eq!(dissolved(&used, &unknown, &[0, 1]), None);
    // Not proved is its own answer: the paths were not found to need them.
    let not_proved = Dissolvable {
        taken: Vec::new(),
        needed: 0,
        unproved: 2,
    };
    assert_eq!(dissolvable(&used, &unknown, &[0, 1], &[]), not_proved);
    // The same for a version the game does not use.
    let mut unused = used.clone();
    unused[0].used = false;
    let known = unused[0].id.clone();
    assert_eq!(dissolved(&unused, &known, &[0, 1]), None);
    assert_eq!(dissolvable(&unused, &known, &[0, 1], &[]), not_proved);
}

#[test]
fn dissolving_keeps_every_number() {
    let used = vec![strip(0x10, 0, 3, 0)];
    let after = dissolved(&used, &used[0].id, &[2, 3]).unwrap();
    assert_eq!(after[0].triangles, used[0].triangles);
    assert!(
        after[0].edges[2]
            .iter()
            .all(|edge| *edge == Beyond::Nothing)
    );
    // Nothing leads onto them any more.
    assert!(!after[0].edges[1].contains(&Beyond::Triangle(2)));
    assert!(!after[0].edges[4].contains(&Beyond::Triangle(3)));
}

proptest! {
    #[test]
    fn detection_never_panics(
        depth in -5000i32..5000,
        squares in 0i32..6,
        door in 0u32..20,
        px in -3000.0f64..3000.0,
    ) {
        let mut shape = strip(0x10, 0, squares, depth);
        shape.doors.push((door, id("a.esp", 1)));
        // Damaged: a triangle naming a corner that is not there.
        shape.triangles.push([0, 1, 9999]);
        shape.edges.push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
        let points = [[px, 0.0, 0.0]];
        let near = near(vec![shape], 0);
        let found = buried(&near, 0, &[], &Protection { points: &points, anchors: &[] });
        prop_assert!(found.candidates.len() <= found.triangles);
        let found = buried(&near, 7, &[], &nothing());
        prop_assert_eq!(found.triangles, 0);
        let used = near.navmeshes.clone();
        let _ = dissolvable(&used, &used[0].id, &[0, 1, 99], &[]);
        let _ = groups(&used[0], &[0, 1, 99]);
    }
}

/// An anchor of `kind` standing on the land (height 0) at `x`, 150.
fn anchor_at(kind: AnchorKind, x: i32) -> Anchor {
    Anchor::point(kind, [x, 150, 0])
}

#[test]
fn every_kind_of_anchor_protects_what_lies_close_with_its_reason() {
    // Eight squares from x 0 to 800, 200 units under the land: every
    // triangle is buried, so the anchor at x 100 decides which are cut.
    for kind in [
        AnchorKind::Activator,
        AnchorKind::NpcStart,
        AnchorKind::SpawnMarker,
        AnchorKind::TravelMarker,
        AnchorKind::IdleMarker,
    ] {
        let anchors = [anchor_at(kind, 100)];
        let found = buried(
            &near(vec![strip(0x10, 0, 8, -200)], 0),
            0,
            &[],
            &Protection {
                points: &[],
                anchors: &anchors,
            },
        );
        assert_eq!(found.buried, 16, "{kind:?}");
        // The triangles of the first squares are refused, each with the
        // anchor as its reason; the far ones are cut.
        assert!(found.protected >= 2, "{kind:?}: {found:?}");
        assert_eq!(found.refused.len(), found.protected);
        assert!(
            found
                .refused
                .iter()
                .all(|(_, reason)| *reason == Reason::Near(kind)),
            "{kind:?}: {found:?}"
        );
        assert!(!found.candidates.contains(&0), "{kind:?}");
        assert!(found.candidates.contains(&15), "{kind:?}");
        assert_eq!(found.candidates.len() + found.protected, 16);
    }
}

#[test]
fn an_anchor_high_above_or_far_away_protects_nothing() {
    let shapes = near(vec![strip(0x10, 0, 8, -200)], 0);
    let high = [Anchor::point(AnchorKind::Activator, [100, 150, 2000])];
    let far = [Anchor::point(AnchorKind::Activator, [5000, 150, 0])];
    for anchors in [&high[..], &far[..]] {
        let found = buried(
            &shapes,
            0,
            &[],
            &Protection {
                points: &[],
                anchors,
            },
        );
        assert_eq!(found.protected, 0);
        assert_eq!(found.candidates.len(), 16);
    }
}

#[test]
fn a_trigger_box_protects_around_its_whole_size() {
    let shapes = near(vec![strip(0x10, 0, 8, -200)], 0);
    // A point at x 0 reaches within 256 and not to the end of the strip;
    // a box 600 half-wide there reaches much further.
    let point = [anchor_at(AnchorKind::Activator, 0)];
    let mut boxed = anchor_at(AnchorKind::Activator, 0);
    boxed.reach = 600;
    let boxed = [boxed];
    let protected = |anchors: &[Anchor]| {
        buried(
            &shapes,
            0,
            &[],
            &Protection {
                points: &[],
                anchors,
            },
        )
        .protected
    };
    assert!(protected(&point) < protected(&boxed));
    assert!(protected(&boxed) >= 12);
}

#[test]
fn the_strongest_reason_is_told() {
    let mut shape = strip(0x10, 0, 6, -200);
    shape.doors.push((0, id("house.esp", 0x900)));
    // An activator right on the door triangle too.
    let anchors = [anchor_at(AnchorKind::Activator, 100)];
    let found = buried(
        &near(vec![shape], 0),
        0,
        &[],
        &Protection {
            points: &[],
            anchors: &anchors,
        },
    );
    let reason_of = |number: u32| {
        found
            .refused
            .iter()
            .find(|(known, _)| *known == number)
            .map(|(_, reason)| *reason)
    };
    assert_eq!(reason_of(0), Some(Reason::Door));
    assert_eq!(reason_of(1), Some(Reason::NextToDoor));
}

#[test]
fn places_characters_walk_to_are_told_as_places() {
    let points = [[350.0, 150.0, 0.0]];
    let found = buried(
        &near(vec![strip(0x10, 0, 6, -200)], 0),
        0,
        &[],
        &Protection {
            points: &points,
            anchors: &[],
        },
    );
    assert!(found.protected > 0);
    assert!(
        found
            .refused
            .iter()
            .all(|(_, reason)| *reason == Reason::Place)
    );
}

#[test]
fn a_place_far_above_buried_paths_protects_nothing_of_them() {
    // Paths a mod lowered thousands of units: the marker above serves nothing
    // down there; a marker a little above them still does.
    let far = [[350.0, 150.0, 4_000.0]];
    let found = buried(
        &near(vec![strip(0x10, 0, 6, -4_000)], 0),
        0,
        &[],
        &Protection {
            points: &far,
            anchors: &[],
        },
    );
    assert_eq!(found.buried, 12);
    assert_eq!(found.candidates.len(), 12, "{found:?}");
    let close = [[350.0, 150.0, -3_800.0]];
    let found = buried(
        &near(vec![strip(0x10, 0, 6, -4_000)], 0),
        0,
        &[],
        &Protection {
            points: &close,
            anchors: &[],
        },
    );
    assert!(found.protected > 0, "{found:?}");
}

#[test]
fn a_triangle_only_a_link_keeps_is_pending() {
    let mut shape = strip(0x10, 0, 6, -200);
    shape.edges[11][2] = Beyond::Link {
        navmesh: id("skyrim.esm", 0x11),
        triangle: 3,
    };
    let found = buried(&near(vec![shape], 0), 0, &[], &nothing());
    assert_eq!(found.pending, vec![11]);
    assert!(!found.candidates.contains(&11));
    assert_eq!(found.protected, 1);
}

#[test]
fn paths_not_far_under_bare_ground_are_left_to_lead_who_walks_there() {
    // Blackreach 3,2: the game's own paths run a hundred units or two under
    // the earth over a road, and characters walk the earth by them.
    let found = buried(&dry(vec![strip(0x10, 0, 6, -200)]), 0, &[], &nothing());
    assert_eq!(found.buried, 12);
    assert!(found.candidates.is_empty(), "{found:?}");
    assert_eq!(found.protected, 12);
    assert_eq!(found.serving.len(), 12);
    assert!(
        found
            .refused
            .iter()
            .all(|(_, reason)| *reason == Reason::GroundAbove)
    );
    // They are not held by a link alone: no dead part frees them.
    assert!(found.pending.is_empty());
    // Up to the margin they are left, beyond it they serve nothing.
    let at = |depth: i32| buried(&dry(vec![strip(0x10, 0, 6, -depth)]), 0, &[], &nothing());
    assert!(at(512).candidates.is_empty());
    assert_eq!(at(513).candidates.len(), 12);
    assert!(at(513).serving.is_empty());
    assert_eq!(at(4_000).candidates.len(), 12);
}

#[test]
fn paths_under_ground_that_has_other_paths_are_cut() {
    // A mod raised the land and laid its own paths on it: the old ones under
    // them lead nobody.
    let found = buried(
        &dry(vec![strip(0x10, 0, 6, -200), strip(0x11, 0, 6, 0)]),
        0,
        &[],
        &nothing(),
    );
    assert_eq!(found.candidates.len(), 12, "{found:?}");
    assert!(found.serving.is_empty());
    // Other paths that are buried themselves cover nothing.
    let found = buried(
        &dry(vec![strip(0x10, 0, 6, -200), strip(0x11, 0, 6, -300)]),
        0,
        &[],
        &nothing(),
    );
    assert!(found.candidates.is_empty());
    assert_eq!(found.serving.len(), 12);
}

#[test]
fn paths_under_a_lake_bed_or_a_cliff_serve_no_ground() {
    // Under deep water nobody walks the land above.
    let found = buried(&near(vec![strip(0x10, 0, 6, -200)], 0), 0, &[], &nothing());
    assert_eq!(found.candidates.len(), 12);
    // Characters wade through water to the knee: that land is walked.
    let mut shallow = dry(vec![strip(0x10, 0, 6, -200)]);
    shallow.ground[0].water = Some(28);
    let found = buried(&shallow, 0, &[], &nothing());
    assert!(found.candidates.is_empty(), "{found:?}");
    assert_eq!(found.serving.len(), 12);
    shallow.ground[0].water = Some(65);
    assert_eq!(buried(&shallow, 0, &[], &nothing()).candidates.len(), 12);
    // Land that rises 400 units every 128: nobody walks it, and half of its
    // relief is taken off the depth, so the paths must lie deeper to be buried.
    let mut steep = dry(vec![strip(0x10, 0, 6, -200)]);
    for (at, height) in steep.ground[0].heights.iter_mut().enumerate() {
        *height = i32::try_from(at % 33).unwrap_or_default() * 400;
    }
    let found = buried(&steep, 0, &[], &nothing());
    assert!(found.serving.is_empty(), "{found:?}");
    // The first square of the strip: the land rises from 0 to 400 over it,
    // the paths lie 200 under its low side and that is no burying.
    assert!(!found.candidates.contains(&0), "{found:?}");
}

#[test]
fn a_finding_held_back_cuts_nothing_and_tells_what_it_did_not_judge() {
    let found = Buried {
        candidates: vec![1, 2, 3],
        triangles: 10,
        buried: 6,
        carried: 1,
        protected: 2,
        refused: vec![(4, Reason::Linked), (5, Reason::Door)],
        not_judged: 0,
        uncertain: 1,
        pending: vec![4],
        serving: Vec::new(),
    };
    let held = found.held_back();
    assert!(held.candidates.is_empty());
    assert!(held.pending.is_empty());
    // The three that would have been cut are no longer counted as buried.
    assert_eq!(held.buried, 3);
    assert_eq!(held.uncertain, 4);
    // What was protected stays told.
    assert_eq!(held.protected, 2);
    assert_eq!(held.refused.len(), 2);
}
