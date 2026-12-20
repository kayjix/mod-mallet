//! Tests of the audit with synthetic cells: one test for each rule.

use mallet_core::facts::RecordId;
use mallet_core::facts::models::{CollisionMesh, ModelMesh};
use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
use mallet_core::facts::objects::{BaseKind, Bounds, Place, PlacedObject};
use mallet_core::{Subject, kinds};
use proptest::prelude::*;

use super::*;
use crate::walkways::Hidden;

fn world() -> RecordId {
    RecordId::new("Skyrim.esm", 0x3C)
}

fn outside() -> Place {
    Place::Exterior {
        worldspace: world(),
    }
}

fn inside() -> Place {
    Place::Interior {
        cell: RecordId::new("Skyrim.esm", 0x100),
    }
}

/// The land of the cell 0, 0: level at `height`.
fn land(height: i32) -> GroundCell {
    GroundCell {
        worldspace: world(),
        x: 0,
        y: 0,
        heights: vec![height; 33 * 33],
        water: None,
    }
}

/// A mesh of the triangles `triangles` over `vertices`, joined along the
/// edges they share.
fn mesh(place: Place, vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
    let sides = |t: &[u32; 3]| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])];
    let edges = triangles
        .iter()
        .enumerate()
        .map(|(number, triangle)| {
            sides(triangle).map(|(a, b)| {
                triangles
                    .iter()
                    .enumerate()
                    .find(|(other, t)| {
                        *other != number
                            && sides(t)
                                .iter()
                                .any(|(c, d)| (a, b) == (*d, *c) || (a, b) == (*c, *d))
                    })
                    .map_or(Beyond::Nothing, |(other, _)| {
                        Beyond::Triangle(u32::try_from(other).unwrap_or(0))
                    })
            })
        })
        .collect();
    NavmeshShape {
        id: RecordId::new("Skyrim.esm", 0x500),
        plugin: "Skyrim.esm".to_owned(),
        used: true,
        place,
        place_name: None,
        vertices,
        triangles,
        edges,
        doors: Vec::new(),
    }
}

/// The thresholds without the rules about flecks and lost paths, so that a
/// test of one rule is not made a test of the others.
fn plain_rules() -> Rules {
    Rules {
        fleck_most_triangles: 0,
        ..Rules::default()
    }
}

/// A strip of `count` triangles of 100 units from the corner `x`, `y`, at
/// height `z`, joined along the edges they share.
fn strip(place: Place, [x, y, z]: [i32; 3], count: usize) -> NavmeshShape {
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for column in 0..=(count / 2 + 1) {
        let at = x + i32::try_from(column).unwrap_or(0) * 100;
        vertices.push([at, y, z]);
        vertices.push([at, y + 100, z]);
    }
    for number in 0..count {
        let a = u32::try_from(number).unwrap_or(0);
        triangles.push(if number % 2 == 0 {
            [a, a + 1, a + 2]
        } else {
            [a, a + 2, a + 1]
        });
    }
    mesh(place, vertices, triangles)
}

/// One triangle of 100 units at the corner `x`, `y`, at height `z`.
fn one(place: Place, [x, y, z]: [i32; 3]) -> NavmeshShape {
    mesh(
        place,
        vec![[x, y, z], [x + 100, y, z], [x, y + 100, z]],
        vec![[0, 1, 2]],
    )
}

fn placed(place: Place, position: [i32; 3]) -> PlacedObject {
    PlacedObject {
        id: RecordId::new("Mod.esp", 0x800),
        plugin: "Mod.esp".to_owned(),
        base: RecordId::new("Mod.esp", 0x801),
        place,
        position,
        rotation: [0, 0, 0],
        scale: 1000,
        persistent: false,
        large: false,
        moved: None,
    }
}

/// The corners of a box and its twelve triangles, as a collision mesh.
fn box_mesh(min: [i32; 3], max: [i32; 3]) -> ModelMesh {
    let points: Vec<[i32; 3]> = (0..8u8)
        .map(|corner| {
            [
                if corner & 1 == 0 { min[0] } else { max[0] },
                if corner & 2 == 0 { min[1] } else { max[1] },
                if corner & 4 == 0 { min[2] } else { max[2] },
            ]
        })
        .collect();
    let triangles = vec![
        [0, 1, 3],
        [0, 3, 2],
        [4, 5, 7],
        [4, 7, 6],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 2, 6],
        [0, 6, 4],
        [1, 3, 7],
        [1, 7, 5],
    ];
    ModelMesh {
        points: Vec::new(),
        triangles: Vec::new(),
        collision: Some(CollisionMesh { points, triangles }),
    }
}

fn audit_with(
    place: &Place,
    meshes: &[NavmeshShape],
    ground: &[GroundCell],
    objects: &[Hidden<'_>],
    anchors: &[Anchor],
) -> CellAudit {
    let rules = plain_rules();
    let scene = Scene::new(place, ground, objects, &|_| false, &rules);
    audit_cell(
        &scene,
        &CellInput {
            meshes,
            official: None,
            anchors,
        },
    )
}

fn audit_land(meshes: &[NavmeshShape], ground: &[GroundCell]) -> CellAudit {
    audit_with(&outside(), meshes, ground, &[], &[])
}

#[test]
fn a_triangle_clearly_under_the_land_is_buried() {
    let audit = audit_land(&[one(outside(), [1000, 1000, -300])], &[land(0)]);
    assert_eq!(audit.meshes[0].buried, vec![0]);
    assert!(audit.is_damaged());
}

#[test]
fn vanilla_like_depths_are_never_flagged() {
    // 16 to 64 units in the ground is how the game lays its paths.
    for depth in [-10, -16, -30, -50, -64] {
        let audit = audit_land(&[one(outside(), [1000, 1000, depth])], &[land(0)]);
        assert_eq!(audit.buried(), 0, "depth {depth}");
        assert!(!audit.is_damaged());
    }
    let audit = audit_land(&[one(outside(), [1000, 1000, -40])], &[land(0)]);
    assert_eq!(audit.shallow(), 1);
}

#[test]
fn every_corner_and_the_middle_must_lie_deep() {
    // One corner near the land: not buried although the middle is deep.
    let slanted = mesh(
        outside(),
        vec![[1000, 1000, -30], [1100, 1000, -300], [1000, 1100, -300]],
        vec![[0, 1, 2]],
    );
    let audit = audit_land(&[slanted], &[land(0)]);
    assert_eq!(audit.buried(), 0);
}

#[test]
fn the_land_unknown_is_counted_and_never_buried() {
    let audit = audit_land(&[one(outside(), [1000, 1000, -500])], &[]);
    assert_eq!(audit.buried(), 0);
    assert_eq!(audit.meshes[0].no_land, 1);
    let broken = GroundCell {
        heights: vec![0; 10],
        ..land(0)
    };
    let audit = audit_land(&[one(outside(), [1000, 1000, -500])], &[broken]);
    assert_eq!(audit.buried(), 0);
}

#[test]
fn inside_there_is_no_land_and_nothing_is_buried() {
    let audit = audit_with(
        &inside(),
        &[one(inside(), [0, 0, -5000])],
        &[land(0)],
        &[],
        &[],
    );
    assert_eq!(audit.buried(), 0);
    assert!(!audit.is_damaged());
}

#[test]
fn a_surface_that_carries_makes_a_buried_triangle_a_floor() {
    // A slab of a model lies under the triangle, 300 under the land.
    let model = box_mesh([-500, -500, -340], [500, 500, -300]);
    let object = placed(outside(), [1000, 1000, 0]);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    let meshes = [one(outside(), [1000, 1000, -295])];
    let audit = audit_with(&outside(), &meshes, &[land(0)], &hidden, &[]);
    assert_eq!(audit.buried(), 0);
    assert_eq!(audit.meshes[0].carried, 1);
    // Without the slab it is buried.
    let audit = audit_with(&outside(), &meshes, &[land(0)], &[], &[]);
    assert_eq!(audit.buried(), 1);
}

#[test]
fn a_triangle_deep_in_a_solid_object_is_inside_and_one_on_its_top_is_not() {
    let model = box_mesh([-300, -300, 0], [300, 300, 300]);
    let object = placed(outside(), [1000, 1000, 0]);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    // The land lies far below, so nothing is buried.
    let ground = [land(-10_000)];
    let deep = [one(outside(), [900, 900, 120])];
    let audit = audit_with(&outside(), &deep, &ground, &hidden, &[]);
    assert_eq!(audit.meshes[0].inside, vec![0]);
    let on_top = [one(outside(), [900, 900, 300])];
    let audit = audit_with(&outside(), &on_top, &ground, &hidden, &[]);
    assert_eq!(audit.inside(), 0);
    assert!(!audit.is_damaged());
    let beside = [one(outside(), [1400, 900, 120])];
    assert_eq!(
        audit_with(&outside(), &beside, &ground, &hidden, &[]).inside(),
        0
    );
}

#[test]
fn where_a_model_was_not_read_the_answer_is_not_judged() {
    let object = placed(outside(), [1000, 1000, 0]);
    let bounds = Bounds {
        min: [-300, -300, 0],
        max: [300, 300, 300],
    };
    let hidden = [Hidden {
        object: &object,
        mesh: None,
        bounds: Some(&bounds),
        kind: Some(BaseKind::Static),
    }];
    // Deep in the box, and buried by the land as well: still not judged.
    let meshes = [one(outside(), [900, 900, 120])];
    let audit = audit_with(&outside(), &meshes, &[land(500)], &hidden, &[]);
    assert_eq!(audit.meshes[0].not_judged, vec![0]);
    assert_eq!(audit.buried() + audit.inside(), 0);
    assert!(!audit.is_damaged());
    // A tree's box says nothing: its crown is open.
    let tree = [Hidden {
        kind: Some(BaseKind::Tree),
        ..Hidden {
            object: &object,
            mesh: None,
            bounds: Some(&bounds),
            kind: None,
        }
    }];
    let audit = audit_with(&outside(), &meshes, &[land(500)], &tree, &[]);
    assert_eq!(audit.not_judged(), 0);
    assert_eq!(audit.buried(), 1);
}

#[test]
fn objects_of_another_place_do_not_count() {
    let model = box_mesh([-300, -300, 0], [300, 300, 300]);
    let object = placed(inside(), [1000, 1000, 0]);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    let meshes = [one(outside(), [900, 900, 120])];
    let audit = audit_with(&outside(), &meshes, &[land(-10_000)], &hidden, &[]);
    assert_eq!(audit.inside(), 0);
}

/// Two separate triangles: 0 and 1.
fn two_apart() -> NavmeshShape {
    mesh(
        outside(),
        vec![
            [0, 0, 0],
            [100, 0, 0],
            [0, 100, 0],
            [3000, 3000, 0],
            [3100, 3000, 0],
            [3000, 3100, 0],
        ],
        vec![[0, 1, 2], [3, 4, 5]],
    )
}

#[test]
fn a_piece_nothing_leads_to_is_an_island() {
    let shapes = [two_apart()];
    let audit = audit_land(&shapes, &[land(0)]);
    assert_eq!(audit.islands.len(), 2);
    assert_eq!(audit.small_islands(), 2);
    assert_eq!(audit.new_islands(), 2);
}

#[test]
fn doors_links_and_markers_explain_a_piece() {
    let mut shape = two_apart();
    shape.doors.push((0, RecordId::new("Skyrim.esm", 0x900)));
    shape.edges[1][0] = Beyond::Link {
        navmesh: RecordId::new("Skyrim.esm", 0x501),
        triangle: 4,
    };
    assert_eq!(audit_land(&[shape], &[land(0)]).islands.len(), 0);
    // A marker 60 units away explains the second piece.
    let anchors = [Anchor {
        kind: AnchorKind::IdleMarker,
        position: [3000, 3060, 0],
        reach: 0,
    }];
    let audit = audit_with(&outside(), &[two_apart()], &[land(0)], &[], &anchors);
    assert_eq!(audit.islands.len(), 1);
    assert_eq!(audit.islands[0].triangles, vec![0]);
}

#[test]
fn islands_are_compared_with_the_official_version() {
    let shapes = [two_apart()];
    let mut one_piece = two_apart();
    one_piece
        .doors
        .push((1, RecordId::new("Skyrim.esm", 0x900)));
    let official = [one_piece];
    let rules = plain_rules();
    let ground = [land(0)];
    let scene = Scene::new(&outside(), &ground, &[], &|_| false, &rules);
    let audit = audit_cell(
        &scene,
        &CellInput {
            meshes: &shapes,
            official: Some(&official),
            anchors: &[],
        },
    );
    assert_eq!(audit.official_islands, Some(1));
    assert_eq!(audit.small_islands(), 2);
    // The island at the origin is in the official version too.
    assert_eq!(audit.new_islands(), 1);
}

#[test]
fn a_large_piece_is_no_small_island() {
    // A strip of 40 triangles.
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for step in 0..21i32 {
        vertices.push([step * 100, 0, 0]);
        vertices.push([step * 100, 100, 0]);
    }
    for step in 0..20u32 {
        let base = step * 2;
        triangles.push([base, base + 1, base + 2]);
        triangles.push([base + 1, base + 3, base + 2]);
    }
    let audit = audit_land(&[mesh(outside(), vertices, triangles)], &[land(0)]);
    assert_eq!(audit.islands.len(), 1);
    assert_eq!(audit.islands[0].triangles.len(), 40);
    assert!(!audit.islands[0].small);
    assert_eq!(audit.new_islands(), 0);
}

fn protected_cell() -> Vec<NavmeshShape> {
    // Triangles 0 to 3 in a row along x, 200 units apart, a door on 0, a
    // link on 3.
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for step in 0..4i32 {
        let x = step * 300;
        let base = u32::try_from(step * 3).unwrap_or(0);
        vertices.extend([[x, 0, 0], [x + 100, 0, 0], [x, 100, 0]]);
        triangles.push([base, base + 1, base + 2]);
    }
    let mut shape = mesh(outside(), vertices, triangles);
    shape.doors.push((0, RecordId::new("Skyrim.esm", 0x900)));
    shape.edges[3][1] = Beyond::Link {
        navmesh: RecordId::new("Skyrim.esm", 0x501),
        triangle: 7,
    };
    vec![shape]
}

#[test]
fn doors_links_and_what_lies_next_to_a_door_are_protected() {
    let shapes = protected_cell();
    let protection = Protection::of(&shapes, &[]);
    assert_eq!(protection.reason(0, 0), Some(Reason::Door));
    // The second triangle starts 200 units from the door's corner: out of
    // the 128 units, and no other reason.
    assert_eq!(protection.reason(0, 1), None);
    assert_eq!(protection.reason(0, 3), Some(Reason::Linked));
    assert_eq!(protection.reason(0, 99), None);
    assert_eq!(protection.reason(9, 0), None);
    assert_eq!(protection.count(), 2);
}

#[test]
fn a_door_protects_its_neighbours_within_128_units() {
    let vertices = vec![
        [0, 0, 0],
        [100, 0, 0],
        [0, 100, 0],
        [200, 0, 0],
        [300, 0, 0],
        [200, 100, 0],
    ];
    let mut shape = mesh(outside(), vertices, vec![[0, 1, 2], [3, 4, 5]]);
    shape.doors.push((0, RecordId::new("Skyrim.esm", 0x900)));
    let protection = Protection::of(&[shape], &[]);
    assert_eq!(protection.reason(0, 1), Some(Reason::NextToDoor));
}

#[test]
fn a_link_protects_the_triangle_in_the_neighbour_it_leads_to() {
    let mut first = one(outside(), [0, 0, 0]);
    first.edges[0][0] = Beyond::Link {
        navmesh: RecordId::new("Skyrim.esm", 0x501),
        triangle: 0,
    };
    let mut second = one(outside(), [5000, 0, 0]);
    second.id = RecordId::new("Skyrim.esm", 0x501);
    let protection = Protection::of(&[first, second], &[]);
    assert_eq!(protection.reason(0, 0), Some(Reason::Linked));
    assert_eq!(protection.reason(1, 0), Some(Reason::LinkedTo));
}

#[test]
fn things_characters_walk_to_protect_a_radius_of_their_own() {
    let shapes = [one(outside(), [1000, 1000, 0])];
    // 200 units away: inside an activator's 256, outside a door's 128.
    let anchor = |kind| Anchor {
        kind,
        position: [800, 1000, 0],
        reach: 0,
    };
    assert_eq!(
        Protection::of(&shapes, &[anchor(AnchorKind::Activator)]).reason(0, 0),
        Some(Reason::Near(AnchorKind::Activator))
    );
    for kind in [
        AnchorKind::NpcStart,
        AnchorKind::SpawnMarker,
        AnchorKind::TravelMarker,
        AnchorKind::IdleMarker,
        AnchorKind::PackageTarget,
    ] {
        assert!(Protection::of(&shapes, &[anchor(kind)]).is_protected(0, 0));
    }
    assert!(!Protection::of(&shapes, &[anchor(AnchorKind::Door)]).is_protected(0, 0));
    assert!(!Protection::of(&shapes, &[anchor(AnchorKind::Furniture)]).is_protected(0, 0));
    // 300 away is out of reach for all.
    let far = Anchor {
        kind: AnchorKind::Activator,
        position: [600, 1000, 0],
        reach: 0,
    };
    assert!(
        Protection::of(&shapes, &[far])
            .triangles(0)
            .next()
            .is_none()
    );
    // Seen from far above or below it is not near either.
    let high = Anchor {
        kind: AnchorKind::Activator,
        position: [1010, 1010, 2000],
        reach: 0,
    };
    assert!(!Protection::of(&shapes, &[high]).is_protected(0, 0));
}

#[test]
fn the_strongest_reason_is_kept() {
    let mut shape = one(outside(), [0, 0, 0]);
    shape.doors.push((0, RecordId::new("Skyrim.esm", 0x900)));
    let anchor = Anchor {
        kind: AnchorKind::Activator,
        position: [10, 10, 0],
        reach: 0,
    };
    assert_eq!(
        Protection::of(&[shape], &[anchor]).reason(0, 0),
        Some(Reason::Door)
    );
}

#[test]
fn destinations_become_anchors_of_their_place_only() {
    use mallet_core::facts::navmeshes::PlacedDestination;
    use mallet_core::reach::DestinationKind;
    let destination = |place: Place, kind| PlacedDestination {
        id: RecordId::new("Skyrim.esm", 1),
        plugin: "Skyrim.esm".to_owned(),
        kind,
        name: None,
        spoken: false,
        place,
        position: [1, 2, 3],
        leads_to: None,
    };
    let anchors = anchors_of(
        &[
            destination(outside(), DestinationKind::MapMarker),
            destination(inside(), DestinationKind::Door),
            destination(outside(), DestinationKind::Used),
        ],
        &outside(),
    );
    assert_eq!(
        anchors.iter().map(|anchor| anchor.kind).collect::<Vec<_>>(),
        vec![AnchorKind::TravelMarker, AnchorKind::PackageTarget]
    );
}

fn rock(position: [i32; 3], half: i32) -> (PlacedObject, ModelMesh) {
    (
        placed(outside(), position),
        box_mesh([-half, -half, 0], [half, half, 100]),
    )
}

fn square_region(x: f64, y: f64, side: f64) -> Vec<[[f64; 3]; 3]> {
    vec![
        [[x, y, 0.0], [x + side, y, 0.0], [x, y + side, 0.0]],
        [
            [x + side, y, 0.0],
            [x + side, y + side, 0.0],
            [x, y + side, 0.0],
        ],
    ]
}

#[test]
fn a_hole_that_follows_a_rock_is_intentional_and_a_bare_one_is_a_gap() {
    let (object, model) = rock([1000, 1000, 0], 40);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    let rules = plain_rules();
    let obstacles = Scene::new(&outside(), &[], &hidden, &|_| false, &rules);
    // The hole is the rock's footprint, with the paths' margin.
    let hole = square_region(960.0, 960.0, 80.0);
    assert_eq!(obstacles.judge_hole(&hole), Hole::Obstacle);
    assert!(obstacles.judge_hole(&hole).is_intentional());
    // Far from any rock, a gap.
    let gap = square_region(3000.0, 3000.0, 200.0);
    assert_eq!(obstacles.judge_hole(&gap), Hole::Gap);
    // Nothing standing anywhere: a gap too.
    assert_eq!(
        Scene::new(&outside(), &[], &[], &|_| false, &rules).judge_hole(&gap),
        Hole::Gap
    );
    // No ground to cover: nothing to fill.
    assert_eq!(obstacles.judge_hole(&[]), Hole::Obstacle);
}

#[test]
fn a_rug_is_no_obstacle_and_an_unread_solid_box_is() {
    let rug_model = box_mesh([-40, -40, 0], [40, 40, 5]);
    let object = placed(outside(), [1000, 1000, 0]);
    let rug = [Hidden {
        object: &object,
        mesh: Some(&rug_model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    let hole = square_region(960.0, 960.0, 80.0);
    let rules = plain_rules();
    let scene = Scene::new(&outside(), &[], &rug, &|_| false, &rules);
    assert_eq!(scene.judge_hole(&hole), Hole::Gap);
    let bounds = Bounds {
        min: [-40, -40, 0],
        max: [40, 40, 100],
    };
    let unread = [Hidden {
        object: &object,
        mesh: None,
        bounds: Some(&bounds),
        kind: Some(BaseKind::Static),
    }];
    let scene = Scene::new(&outside(), &[], &unread, &|_| false, &rules);
    assert_eq!(scene.judge_hole(&hole), Hole::Obstacle);
}

#[test]
fn a_hole_in_a_wood_is_intentional() {
    let (object, model) = rock([1500, 1500, 0], 50);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    // A hole 1000 units wide with one big rock in its middle: less than
    // 80 % of it lies near a rock, but the middle is a wood.
    let hole = square_region(1000.0, 1000.0, 1000.0);
    let rules = plain_rules();
    let scene = Scene::new(&outside(), &[], &hidden, &|_| false, &rules);
    assert_eq!(scene.judge_hole(&hole), Hole::Wood);
}

#[test]
fn the_finding_is_a_note_about_a_place() {
    let audit = audit_land(&[one(outside(), [1000, 1000, -300])], &[land(0)]);
    let place = exterior_key("Tamriel", 42, -23);
    assert_eq!(place, "Tamriel|42,-23");
    let finding = damaged_paths(&place, &audit).expect("damaged");
    assert_eq!(finding.kind, kinds::NAVMESHES_PATHS_DAMAGED.id);
    assert_eq!(finding.severity, mallet_core::Severity::Info);
    assert_eq!(
        finding.subject,
        Subject::Place {
            place: place.clone()
        }
    );
    assert_eq!(finding.subject.identity(), "place:Tamriel|42,-23");
    assert_eq!(finding.args["buried"], mallet_core::ArgValue::Number(1));
    assert_eq!(finding.args["floating"], mallet_core::ArgValue::Number(0));
    assert_eq!(interior_key("RiftenStables"), "cell:RiftenStables");
    // Nothing damaged, no finding; islands alone are not damage.
    let healthy = audit_land(&[one(outside(), [1000, 1000, 0])], &[land(0)]);
    assert!(damaged_paths(&place, &healthy).is_none());
}

fn arbitrary_point() -> impl Strategy<Value = [i32; 3]> {
    prop::array::uniform3(prop_oneof![-5000i32..5000, any::<i32>()])
}

fn arbitrary_shape() -> impl Strategy<Value = NavmeshShape> {
    (
        prop::collection::vec(arbitrary_point(), 0..12),
        prop::collection::vec(prop::array::uniform3(0u32..16), 0..12),
        prop::collection::vec(
            prop::array::uniform3(prop_oneof![
                Just(Beyond::Nothing),
                (0u32..20).prop_map(Beyond::Triangle),
                (0u32..20).prop_map(|triangle| Beyond::Link {
                    navmesh: RecordId::new("Skyrim.esm", 0x500),
                    triangle,
                }),
            ]),
            0..8,
        ),
        prop::collection::vec(0u32..20, 0..3),
        any::<bool>(),
    )
        .prop_map(
            |(vertices, triangles, edges, doors, interior)| NavmeshShape {
                id: RecordId::new("Skyrim.esm", 0x500),
                plugin: "Skyrim.esm".to_owned(),
                used: true,
                place: if interior { inside() } else { outside() },
                place_name: None,
                vertices,
                triangles,
                edges,
                doors: doors
                    .into_iter()
                    .map(|triangle| (triangle, RecordId::new("Skyrim.esm", 0x900)))
                    .collect(),
            },
        )
}

fn arbitrary_model() -> impl Strategy<Value = ModelMesh> {
    let points = || prop::collection::vec(arbitrary_point(), 0..10);
    let triangles = || prop::collection::vec(prop::array::uniform3(0u32..14), 0..10);
    (points(), triangles(), points(), triangles(), any::<bool>()).prop_map(
        |(points, triangles, cpoints, ctriangles, with)| ModelMesh {
            points,
            triangles,
            collision: with.then_some(CollisionMesh {
                points: cpoints,
                triangles: ctriangles,
            }),
        },
    )
}

proptest! {
    #[test]
    fn the_audit_never_panics_on_nonsense(
        shapes in prop::collection::vec(arbitrary_shape(), 0..3),
        official in prop::collection::vec(arbitrary_shape(), 0..3),
        models in prop::collection::vec(arbitrary_model(), 0..3),
        positions in prop::collection::vec(arbitrary_point(), 0..3),
        scale in prop_oneof![Just(1000i32), Just(0), Just(-5), any::<i32>()],
        rotation in prop::array::uniform3(any::<i32>()),
        (cut, mut heights) in (0usize..3, prop::collection::vec(-3000i32..3000, 33 * 33)),
        anchors in prop::collection::vec(arbitrary_point(), 0..4),
        interior in any::<bool>(),
        unread in any::<bool>(),
    ) {
        let place = if interior { inside() } else { outside() };
        heights.truncate([0, 7, 33 * 33][cut]);
        let ground = [GroundCell { heights, ..land(0) }];
        let objects: Vec<PlacedObject> = positions
            .iter()
            .map(|position| PlacedObject {
                scale,
                rotation,
                ..placed(place.clone(), *position)
            })
            .collect();
        let bounds = Bounds { min: [-100, -100, 0], max: [100, 100, 200] };
        let hidden: Vec<Hidden<'_>> = objects
            .iter()
            .zip(models.iter().cycle())
            .map(|(object, model)| Hidden {
                object,
                mesh: (!unread).then_some(model),
                bounds: Some(&bounds),
                kind: Some(BaseKind::Static),
            })
            .collect();
        let anchors: Vec<Anchor> = anchors
            .into_iter()
            .map(|position| Anchor::point(AnchorKind::Activator, position))
            .collect();
        let rules = Rules::default();
        let scene = Scene::new(&place, &ground, &hidden, &|_| false, &rules);
        let audit = audit_cell(
            &scene,
            &CellInput {
                meshes: &shapes,
                official: Some(&official),
                anchors: &anchors,
            },
        );
        let before = audit_cell(
            &scene,
            &CellInput { meshes: &official, official: None, anchors: &anchors },
        );
        let fresh = audit.without_inherited(&shapes, &official, &before);
        prop_assert!(fresh.buried() <= audit.buried());
        prop_assert!(fresh.inside() <= audit.inside());
        let _ = (audit.buried(), audit.inside(), audit.new_islands(), audit.is_damaged());
        let protection = Protection::of(&shapes, &anchors);
        let _ = (protection.count(), protection.reason(0, 0));
        let _ = scene.judge_hole(&square_region(0.0, 0.0, 300.0));
        let _ = damaged_paths("Tamriel|0,0", &audit);
    }

    #[test]
    fn a_hole_is_judged_whatever_its_shape(
        corners in prop::collection::vec(prop::array::uniform3(-1.0e12f64..1.0e12), 0..4),
    ) {
        let region: Vec<[[f64; 3]; 3]> = corners
            .chunks(3)
            .filter_map(|chunk| Some([*chunk.first()?, *chunk.get(1)?, *chunk.get(2)?]))
            .collect();
        let rules = Rules::default();
        let _ = Scene::new(&outside(), &[], &[], &|_| false, &rules).judge_hole(&region);
    }
}

#[test]
fn a_piece_of_landscape_is_no_solid_to_lie_inside_of() {
    let model = box_mesh([-300, -300, 0], [300, 300, 300]);
    let object = placed(outside(), [1000, 1000, 0]);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&model),
        bounds: None,
        kind: Some(BaseKind::Static),
    }];
    let ground = [land(-10_000)];
    let meshes = [one(outside(), [900, 900, 120])];
    let rules = plain_rules();
    let audit = |natural: bool| {
        let scene = Scene::new(&outside(), &ground, &hidden, &|_| natural, &rules);
        audit_cell(
            &scene,
            &CellInput {
                meshes: &meshes,
                official: None,
                anchors: &[],
            },
        )
    };
    assert_eq!(audit(false).inside(), 1);
    assert_eq!(audit(true).inside(), 0);
    // It still stands in the way of a hole.
    let scene = Scene::new(&outside(), &ground, &hidden, &|_| true, &rules);
    assert_eq!(
        scene.judge_hole(&square_region(900.0, 900.0, 200.0)),
        Hole::Obstacle
    );
}

#[test]
fn models_that_are_only_drawn_are_not_solids() {
    assert!(is_drawn_only("meshes/sky/cloudshape01.nif"));
    assert!(is_drawn_only("meshes/effects/ambient/fxmistlow01long.nif"));
    assert!(is_drawn_only("meshes/magic/clearskyfogfx512.nif"));
    assert!(!is_drawn_only("meshes/landscape/rocks/rockl01.nif"));
    assert!(!is_drawn_only(""));
}

#[test]
fn a_path_under_the_water_is_judged_against_no_land() {
    let wet = GroundCell {
        water: Some(50),
        ..land(0)
    };
    let audit = audit_land(&[one(outside(), [1000, 1000, -400])], &[wet]);
    assert_eq!(audit.buried(), 0);
    assert_eq!(audit.meshes[0].wet, 1);
    // Above the water's surface the land counts again.
    let wet = GroundCell {
        water: Some(-500),
        ..land(0)
    };
    assert_eq!(
        audit_land(&[one(outside(), [1000, 1000, -400])], &[wet]).buried(),
        1
    );
}

#[test]
fn damage_the_official_version_has_too_is_not_a_mods() {
    // Two triangles under the land; the official version has the first.
    let both = mesh(
        outside(),
        vec![
            [1000, 1000, -400],
            [1100, 1000, -400],
            [1000, 1100, -400],
            [2000, 1000, -400],
            [2100, 1000, -400],
            [2000, 1100, -400],
        ],
        vec![[0, 1, 2], [3, 4, 5]],
    );
    let old = mesh(
        outside(),
        vec![[1000, 1000, -400], [1100, 1000, -400], [1000, 1100, -400]],
        vec![[2, 0, 1]],
    );
    let ground = [land(0)];
    let now = audit_land(std::slice::from_ref(&both), &ground);
    assert_eq!(now.buried(), 2);
    let before = audit_land(std::slice::from_ref(&old), &ground);
    assert_eq!(before.buried(), 1);
    let fresh = now.without_inherited(
        std::slice::from_ref(&both),
        std::slice::from_ref(&old),
        &before,
    );
    assert_eq!(fresh.buried(), 1);
    assert_eq!(fresh.meshes[0].buried, vec![1]);
    assert_eq!(fresh.meshes[0].buried_depths.len(), 1);
    // A mesh the official version does not have is all new.
    let mut other = old.clone();
    other.id = RecordId::new("Skyrim.esm", 0x777);
    let fresh = now.without_inherited(std::slice::from_ref(&both), &[other], &before);
    assert_eq!(fresh.buried(), 2);
    assert!(fresh.meshes[0].is_damaged());
}

#[test]
fn an_island_is_only_hidden_by_the_same_mesh() {
    // Two meshes with the island at the same place; only the first had it
    // in the official version.
    let first = two_apart();
    let mut second = two_apart();
    second.id = RecordId::new("Skyrim.esm", 0x778);
    let mut official_first = two_apart();
    official_first
        .doors
        .push((1, RecordId::new("Skyrim.esm", 0x900)));
    let mut official_second = second.clone();
    official_second
        .doors
        .push((0, RecordId::new("Skyrim.esm", 0x901)));
    official_second
        .doors
        .push((1, RecordId::new("Skyrim.esm", 0x901)));
    let meshes = [first, second];
    let official = [official_first, official_second];
    let rules = plain_rules();
    let ground = [land(0)];
    let scene = Scene::new(&outside(), &ground, &[], &|_| false, &rules);
    let audit = audit_cell(
        &scene,
        &CellInput {
            meshes: &meshes,
            official: Some(&official),
            anchors: &[],
        },
    );
    // Mesh 0: the island at the origin is official, the far one is new.
    // Mesh 1 had no island at all, so both of its are new, though the
    // first mesh had one at the origin.
    let new: Vec<(usize, bool)> = audit
        .islands
        .iter()
        .map(|island| (island.mesh, island.in_official == Some(true)))
        .collect();
    assert_eq!(new, vec![(0, true), (0, false), (1, false), (1, false)]);
}

/// The audit of `meshes` over the level land at `height`, with the rules of
/// the calibration (the default).
fn audit_calibrated(meshes: &[NavmeshShape], height: i32) -> CellAudit {
    let rules = Rules::default();
    let ground = [land(height)];
    let scene = Scene::new(&outside(), &ground, &[], &|_| false, &rules);
    audit_cell(
        &scene,
        &CellInput {
            meshes,
            official: None,
            anchors: &[],
        },
    )
}

/// A strip of `total` triangles on the land (height 0) of which the corners
/// numbered `deep` lie `depth` under it.
fn strip_with_deep(
    total: usize,
    deep: std::ops::RangeInclusive<usize>,
    depth: i32,
) -> NavmeshShape {
    let mut shape = strip(outside(), [1000, 1000, 0], total);
    for (number, vertex) in shape.vertices.iter_mut().enumerate() {
        if deep.contains(&number) {
            vertex[2] = -depth;
        }
    }
    shape
}

#[test]
fn a_fleck_of_a_few_triangles_in_the_ground_is_not_damage() {
    // Three triangles 300 under the land: a seam of the land, counted.
    let audit = audit_calibrated(&[strip_with_deep(12, 4..=8, 300)], 0);
    assert_eq!(audit.buried(), 0);
    assert_eq!(audit.meshes[0].flecks, 3);
    assert!(!audit.is_damaged());
    // Four are a stretch of path in the ground.
    let audit = audit_calibrated(&[strip_with_deep(12, 4..=9, 300)], 0);
    assert_eq!(audit.buried(), 4);
    assert_eq!(audit.meshes[0].flecks, 0);
    assert_eq!(audit.meshes[0].buried_depths.len(), 4);
}

#[test]
fn paths_far_under_the_land_or_buried_almost_whole_are_still_damage() {
    // A mod that raises a mountain over a village buries meshes the way the
    // game's own world edge does (Tamriel 44,-14: 94 % of a mesh, 780 to
    // 2,500 units deep): nothing in the cell tells them apart, so nothing is
    // hidden by depth or by share; the comparison with the game alone is
    // what leaves out the game's own.
    let audit = audit_calibrated(&[strip_with_deep(12, 4..=9, 2500)], 0);
    assert_eq!(audit.buried(), 4);
    let audit = audit_calibrated(&[strip_with_deep(10, 1..=11, 800)], 0);
    assert_eq!(audit.buried(), 9);
    assert!(audit.is_damaged());
}

#[test]
fn the_shells_of_ruins_outside_are_no_solids_to_lie_inside_of() {
    assert!(is_ruin_shell(
        "meshes/dungeons/dwemer/bghalls/dwehallbgendcapexbg01.nif"
    ));
    assert!(is_ruin_shell(
        "meshes/dungeons/nordic/exterior/towers/nortowerruins01.nif"
    ));
    assert!(!is_ruin_shell(
        "meshes/architecture/whiterun/wrbuildings/wrhouse01.nif"
    ));
    assert!(!is_ruin_shell("meshes/clutter/crate01.nif"));
}

#[test]
fn the_grid_of_solids_changes_no_answer() {
    use crate::walkways::Solids;
    // A field of boxes and a huge one, and triangles all over: asked of the
    // solids near the spot or of every one in turn, the answer is the same.
    let model = box_mesh([-300, -300, 0], [300, 300, 600]);
    let huge = box_mesh([-90_000, -90_000, 0], [90_000, 90_000, 20]);
    let mut objects = Vec::new();
    for column in 0..12 {
        for row in 0..12 {
            objects.push(placed(
                outside(),
                [column * 1500 - 5000, row * 1500 - 5000, 0],
            ));
        }
    }
    let giant = placed(outside(), [0, 0, -100]);
    let mut hidden: Vec<Hidden<'_>> = objects
        .iter()
        .map(|object| Hidden {
            object,
            mesh: Some(&model),
            bounds: None,
            kind: Some(BaseKind::Static),
        })
        .collect();
    hidden.push(Hidden {
        object: &giant,
        mesh: Some(&huge),
        bounds: None,
        kind: Some(BaseKind::Static),
    });
    let solids = Solids::of(&hidden);
    let mut inside = 0;
    for x in (-6000..12_000).step_by(350) {
        for y in (-6000..12_000).step_by(410) {
            for z in [-50.0, 10.0, 100.0, 300.0, 700.0] {
                let (x, y) = (f64::from(x), f64::from(y));
                let triangle = [[x, y, z], [x + 90.0, y, z], [x, y + 90.0, z]];
                let fast = solids.hold_triangle(triangle);
                assert_eq!(
                    fast,
                    solids.hold_triangle_unindexed(triangle),
                    "{x} {y} {z}"
                );
                inside += usize::from(fast);
            }
        }
    }
    assert!(inside > 0);
    assert!(solids.holds_point([1000.0, 1000.0, 300.0]));
    assert!(!solids.holds_point([80_000.0, 80_000.0, 3000.0]));
}

#[test]
fn a_damaged_triangle_near_an_anchor_is_told_apart_with_its_reason() {
    let shape = one(outside(), [1000, 1000, -300]);
    // Buried: every kind of anchor within 256 units of it protects it.
    for kind in [
        AnchorKind::Activator,
        AnchorKind::NpcStart,
        AnchorKind::SpawnMarker,
        AnchorKind::TravelMarker,
    ] {
        let anchors = [Anchor::point(kind, [1040, 1040, -250])];
        let audit = audit_with(
            &outside(),
            std::slice::from_ref(&shape),
            &[land(0)],
            &[],
            &anchors,
        );
        assert_eq!(audit.meshes[0].buried, vec![0], "{kind:?}");
        assert_eq!(audit.meshes[0].protected, vec![(0, Reason::Near(kind))]);
        assert_eq!((audit.protected(), audit.cuttable()), (1, 0));
    }
    // An anchor 600 units away, or a trigger box that reaches that far.
    let far = [Anchor::point(AnchorKind::Activator, [1640, 1040, -250])];
    let audit = audit_with(
        &outside(),
        std::slice::from_ref(&shape),
        &[land(0)],
        &[],
        &far,
    );
    assert_eq!((audit.protected(), audit.cuttable()), (0, 1));
    let boxed = [Anchor {
        reach: 500,
        ..far[0]
    }];
    let audit = audit_with(&outside(), &[shape], &[land(0)], &[], &boxed);
    assert_eq!((audit.protected(), audit.cuttable()), (1, 0));
}

#[test]
fn a_damaged_door_or_linked_triangle_is_protected_whatever_stands_near() {
    let mut door = one(outside(), [1000, 1000, -300]);
    door.doors.push((0, RecordId::new("Skyrim.esm", 0x900)));
    let audit = audit_land(&[door], &[land(0)]);
    assert_eq!(audit.meshes[0].protected, vec![(0, Reason::Door)]);
    let mut linked = one(outside(), [1000, 1000, -300]);
    linked.edges[0][0] = Beyond::Link {
        navmesh: RecordId::new("Skyrim.esm", 0x501),
        triangle: 4,
    };
    let audit = audit_land(&[linked], &[land(0)]);
    assert_eq!(audit.meshes[0].protected, vec![(0, Reason::Linked)]);
    // Nothing protects a lone buried triangle.
    let audit = audit_land(&[one(outside(), [1000, 1000, -300])], &[land(0)]);
    assert_eq!(audit.protected(), 0);
    assert_eq!(audit.cuttable(), 1);
}

#[test]
fn placed_anchors_become_anchors_of_their_place_with_the_reach_of_their_box() {
    use mallet_core::facts::navmeshes::{PlacedAnchor, PlacedAnchorKind};
    let placed = |kind, place: Place, extent| PlacedAnchor {
        id: RecordId::new("Skyrim.esm", 0x100),
        plugin: "Skyrim.esm".to_owned(),
        kind,
        place,
        position: [1, 2, 3],
        extent,
    };
    let list = [
        placed(PlacedAnchorKind::Activator, outside(), [300, 400, 100]),
        placed(PlacedAnchorKind::NpcStart, outside(), [0; 3]),
        placed(PlacedAnchorKind::SpawnMarker, outside(), [0; 3]),
        placed(PlacedAnchorKind::Marker, outside(), [0; 3]),
        placed(PlacedAnchorKind::Marker, inside(), [0; 3]),
    ];
    let found = anchors_of_placed(&list, &outside());
    let kinds: Vec<AnchorKind> = found.iter().map(|anchor| anchor.kind).collect();
    assert_eq!(
        kinds,
        vec![
            AnchorKind::Activator,
            AnchorKind::NpcStart,
            AnchorKind::SpawnMarker,
            AnchorKind::TravelMarker,
        ]
    );
    // The horizontal diagonal of a box 300 by 400 is 500.
    assert_eq!(found[0].reach, 500);
    assert!((found[0].radius() - 756.0).abs() < 1e-9);
    assert!((found[1].radius() - TRIGGER_RADIUS).abs() < 1e-9);
    assert_eq!(anchors_of_placed(&list, &inside()).len(), 1);
    // A box half a world wide reaches no further than a quarter of a cell.
    let huge = placed(PlacedAnchorKind::Activator, outside(), [9000, 9000, 9000]);
    assert_eq!(anchors_of_placed(&[huge], &outside())[0].reach, 1024);
}

proptest! {
    #[test]
    fn protection_never_panics_whatever_the_anchors(
        positions in prop::collection::vec(prop::array::uniform3(-1.0e6f64..1.0e6), 0..6),
        reaches in prop::collection::vec(any::<i32>(), 0..6),
        extents in prop::collection::vec(prop::array::uniform3(any::<i32>()), 0..6),
    ) {
        use mallet_core::facts::navmeshes::{PlacedAnchor, PlacedAnchorKind};
        let mut anchors: Vec<Anchor> = positions
            .iter()
            .zip(reaches.iter().cycle())
            .map(|(position, reach)| Anchor {
                kind: AnchorKind::Activator,
                #[allow(clippy::cast_possible_truncation)]
                position: position.map(|value| value as i32),
                reach: *reach,
            })
            .collect();
        let placed: Vec<PlacedAnchor> = extents
            .iter()
            .map(|extent| PlacedAnchor {
                id: RecordId::new("Skyrim.esm", 1),
                plugin: "Skyrim.esm".to_owned(),
                kind: PlacedAnchorKind::Activator,
                place: outside(),
                position: [0; 3],
                extent: *extent,
            })
            .collect();
        anchors.extend(anchors_of_placed(&placed, &outside()));
        let shapes = [one(outside(), [1000, 1000, -300])];
        let audit = audit_with(&outside(), &shapes, &[land(0)], &[], &anchors);
        prop_assert!(audit.protected() <= audit.buried() + audit.inside());
        let _ = audit.cuttable();
    }
}

#[test]
fn a_path_parked_far_under_the_sea_floor_is_buried_but_a_net_on_it_is_not() {
    let sea = GroundCell {
        water: Some(0),
        ..land(-5000)
    };
    // 15,000 units under the sea floor: parked there by a mod.
    let parked = audit_land(
        &[one(outside(), [1000, 1000, -20000])],
        std::slice::from_ref(&sea),
    );
    assert_eq!(parked.meshes[0].buried, vec![0]);
    // 300 units under it, or on it: a net for swimming.
    for z in [-5300, -5000, -4900] {
        let net = audit_land(
            &[one(outside(), [1000, 1000, z])],
            std::slice::from_ref(&sea),
        );
        assert_eq!(net.buried(), 0, "z {z}");
    }
}

#[test]
fn a_triangle_high_in_the_air_with_nothing_under_it_floats() {
    let audit = audit_land(&[one(outside(), [1000, 1000, 800])], &[land(0)]);
    assert_eq!(audit.meshes[0].floating, vec![0]);
    assert_eq!(audit.floating(), 1);
    assert!(audit.is_damaged());
    // The note of the place says so: it is not told as nothing buried and
    // nothing inside.
    let finding = damaged_paths(&exterior_key("Somewhere", 0, 0), &audit).expect("damaged");
    assert_eq!(finding.args["floating"], mallet_core::ArgValue::Number(1));
    assert_eq!(finding.args["buried"], mallet_core::ArgValue::Number(0));
    assert_eq!(finding.args["inside"], mallet_core::ArgValue::Number(0));
    // Close over the land it does not.
    let low = audit_land(&[one(outside(), [1000, 1000, 250])], &[land(0)]);
    assert_eq!(low.floating(), 0);
}

#[test]
fn a_floor_under_a_triangle_in_the_air_holds_it() {
    let object = placed(outside(), [1050, 1050, 780]);
    let bounds = Bounds {
        min: [-300, -300, -50],
        max: [300, 300, 50],
    };
    let hidden = [Hidden {
        object: &object,
        mesh: None::<&ModelMesh>,
        bounds: Some(&bounds),
        kind: Some(BaseKind::Static),
    }];
    let audit = audit_with(
        &outside(),
        &[one(outside(), [1000, 1000, 800])],
        &[land(0)],
        &hidden,
        &[],
    );
    assert_eq!(audit.floating(), 0);
}

#[test]
fn what_hangs_over_the_water_is_judged_against_its_surface() {
    let sea = GroundCell {
        water: Some(0),
        ..land(-5000)
    };
    assert_eq!(
        audit_land(
            &[one(outside(), [1000, 1000, 100])],
            std::slice::from_ref(&sea)
        )
        .floating(),
        0
    );
    assert_eq!(
        audit_land(&[one(outside(), [1000, 1000, 600])], &[sea]).floating(),
        1
    );
}

#[test]
fn a_floating_triangle_the_official_version_has_too_is_the_games() {
    let own = one(outside(), [1000, 1000, 800]);
    let audit = audit_land(std::slice::from_ref(&own), &[land(0)]);
    let known = audit_land(std::slice::from_ref(&own), &[land(0)]);
    let left = audit.without_inherited(
        std::slice::from_ref(&own),
        std::slice::from_ref(&own),
        &known,
    );
    assert_eq!(left.floating(), 0);
}
