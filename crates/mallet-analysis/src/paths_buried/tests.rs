#![allow(clippy::assert_is_empty)]

use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::GroundCell;
use mallet_core::facts::objects::{Bounds, PlacedObject};
use mallet_core::reach::DestinationKind;
use proptest::prelude::*;

use super::*;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

fn world() -> RecordId {
    id("skyrim.esm", 0x3C)
}

/// A land of flat ground at `height` in cell 0,0.
fn land(height: i32) -> GroundCell {
    GroundCell {
        worldspace: world(),
        x: 0,
        y: 0,
        heights: vec![height; 33 * 33],
        water: None,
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
        &Protection { points: &points },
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
    let (taken, needed) = dissolvable(&used, &used[0].id, &candidates, &destinations);
    // The bridge to the bench is needed; the island is nothing anybody
    // reaches (the bench on it is already cut off) and may go.
    assert!(taken.contains(&16), "{taken:?}");
    assert!(!taken.contains(&12), "{taken:?}");
    assert!(needed >= 4, "{needed}");
    // Without a place on the yard nothing is lost by dissolving it all.
    let (taken, needed) = dissolvable(&used, &used[0].id, &candidates, &[]);
    assert_eq!(taken, candidates);
    assert_eq!(needed, 0);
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
fn dissolving_keeps_every_number() {
    let used = vec![strip(0x10, 0, 3, 0)];
    let after = dissolved(&used, &used[0].id, &[2, 3]);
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
        let found = buried(&near, 0, &[], &Protection { points: &points });
        prop_assert!(found.candidates.len() <= found.triangles);
        let found = buried(&near, 7, &[], &nothing());
        prop_assert_eq!(found.triangles, 0);
        let used = near.navmeshes.clone();
        let _ = dissolvable(&used, &used[0].id, &[0, 1, 99], &[]);
        let _ = groups(&used[0], &[0, 1, 99]);
    }
}
