#![allow(clippy::cast_possible_truncation, clippy::assert_is_empty)]

use mallet_core::facts::models::{CollisionMesh, ModelMesh};

use super::*;

/// An object of `owner` whose origin is at the bottom middle of its box,
/// `size` big, at `position`.
pub(crate) fn boxed(
    owner: &str,
    local_id: u32,
    position: [f64; 3],
    size: [f64; 3],
) -> SceneObject<'static> {
    let [width, depth, height] = size;
    SceneObject {
        id: ObjectRef {
            plugin: format!("{owner}.esp"),
            local_id,
        },
        owner: format!("{owner}.esp"),
        position,
        rotation: [0.0; 3],
        scale: 1.0,
        min: [-width / 2.0, -depth / 2.0, 0.0],
        max: [width / 2.0, depth / 2.0, height],
        mesh: None,
        kind: None,
        natural: false,
        anchored: false,
    }
}

pub(crate) fn scene_of(objects: Vec<SceneObject<'static>>) -> Scene<'static> {
    Scene {
        place: "Tamriel".to_owned(),
        objects,
        ground: Ground::default(),
        carryables: Vec::new(),
    }
}

fn reference(owner: &str, local_id: u32) -> ObjectRef {
    ObjectRef {
        plugin: format!("{owner}.esp"),
        local_id,
    }
}

/// One cell, its land at `land(x, y)`, with water at `water`.
fn ground_of(land: impl Fn(f64, f64) -> f32, water: Option<f32>) -> Ground {
    let mut heights = Vec::new();
    for row in 0..33 {
        for column in 0..33 {
            heights.push(land(f64::from(column) * 128.0, f64::from(row) * 128.0));
        }
    }
    Ground::new(vec![LandCell {
        x: 0,
        y: 0,
        heights,
        water,
    }])
}

/// Where the proposal puts a member: its box after the move.
fn after(scene: &Scene<'_>, found: &SeparationProposals, id: &ObjectRef) -> Option<Obb> {
    let variant = found.variants.first()?;
    let moved = variant.moves.iter().find(|m| &m.object == id)?;
    let object = scene.objects.iter().find(|o| &o.id == id)?;
    let position = [
        object.position[0] + f64::from(moved.offset[0]),
        object.position[1] + f64::from(moved.offset[1]),
        object.position[2] + f64::from(moved.offset[2]),
    ];
    let [rx, ry, rz] = object.rotation;
    let rotation = shapes::placed(rx, ry, rz + f64::from(moved.turn).to_radians());
    Some(Obb::of(
        position,
        &rotation,
        object.scale,
        object.min,
        object.max,
    ))
}

fn cube_mesh(half: f64, height: f64) -> ModelMesh {
    #[allow(clippy::cast_possible_truncation)]
    let (h, t) = (half as i32, height as i32);
    let points = vec![
        [-h, -h, 0],
        [h, -h, 0],
        [h, h, 0],
        [-h, h, 0],
        [-h, -h, t],
        [h, -h, t],
        [h, h, t],
        [-h, h, t],
    ];
    let triangles = vec![
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    ModelMesh {
        points: points.clone(),
        triangles: triangles.clone(),
        collision: Some(CollisionMesh { points, triangles }),
    }
}

/// Two boats in water, one inside the other, with a pier and a crate on
/// the smaller one's deck.
fn harbour() -> Scene<'static> {
    let mut scene = scene_of(vec![
        boxed("big", 1, [2000.0, 2000.0, 0.0], [700.0, 160.0, 100.0]),
        boxed("big", 2, [2000.0, 2000.0, 100.0], [60.0, 60.0, 60.0]),
        boxed("big", 3, [2100.0, 2000.0, 100.0], [60.0, 60.0, 60.0]),
        boxed("small", 4, [2200.0, 2050.0, 0.0], [300.0, 120.0, 80.0]),
        boxed("small", 5, [2200.0, 2050.0, 80.0], [50.0, 50.0, 50.0]),
        // A pier on the north side.
        boxed("pier", 6, [2000.0, 2300.0, 0.0], [1400.0, 200.0, 20.0]),
    ]);
    scene.ground = ground_of(|_, _| -400.0, Some(0.0));
    scene
}

#[test]
fn two_boats_inside_each_other_are_set_apart_on_the_water() {
    let scene = harbour();
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    assert_eq!(found.groups.len(), 2);
    // The crates go with their boats.
    assert_eq!(
        found.groups.first().map(|group| group.objects.len()),
        Some(3)
    );
    assert_eq!(
        found.groups.get(1).map(|group| group.objects.len()),
        Some(2)
    );
    assert_eq!(
        found.groups.first().map(|group| group.ground),
        Some(GroundKind::Water)
    );
    // The smaller, less tied side moves.
    assert_eq!(found.moving, Some(1));
    assert!(!found.variants.is_empty(), "{found:?}");
    for variant in &found.variants {
        // On water the height stays.
        assert!(variant.moves.iter().all(|moved| moved.offset[2] == 0));
        assert_eq!(variant.moves.len(), 2);
    }
    // Nothing overlaps afterwards, and the pier keeps its free space.
    let boat = after(&scene, &found, &reference("small", 4)).expect("boat");
    let big = body_of(scene.objects.first().expect("big"));
    assert!(boat.depth(&big.obb) <= BOX_TOLERANCE);
    let pier = body_of(scene.objects.get(5).expect("pier"));
    assert!(boat.depth(&pier.obb.grown(WALK_CLEARANCE, WALK_HEADROOM)) <= 8.0);
}

#[test]
fn variants_differ_and_come_best_first() {
    let found = propose(
        &harbour(),
        [&[reference("big", 1)], &[reference("small", 4)]],
    );
    assert!(found.variants.len() >= 2, "{found:?}");
    let scores: Vec<u32> = found.variants.iter().map(|v| v.score).collect();
    assert_eq!(
        found.variants.first().map(|v| v.kind),
        Some(VariantKind::Nearest)
    );
    assert!(scores.iter().skip(1).all(|score| *score <= 100));
    for (at, variant) in found.variants.iter().enumerate() {
        for other in found.variants.iter().skip(at + 1) {
            assert_ne!(variant.kind, other.kind);
            assert_ne!(variant.moves, other.moves);
        }
    }
}

#[test]
fn a_boat_is_never_set_down_on_land() {
    // Land rises east of x = 2600: a shore.
    let mut scene = harbour();
    scene.ground = ground_of(|x, _| if x > 2600.0 { 300.0 } else { -400.0 }, Some(0.0));
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    for variant in &found.variants {
        for moved in &variant.moves {
            let x = f64::from(moved.from[0] + moved.offset[0]);
            assert!(x < 2600.0 + 400.0, "{moved:?}");
        }
    }
    // Every footprint sample of the moved boat is over water.
    let boat = after(&scene, &found, &reference("small", 4)).expect("boat");
    for [x, y, _] in boat.footprint() {
        assert!(scene.ground.height(x, y).is_some_and(|land| land < 0.0));
    }
}

#[test]
fn a_building_follows_the_slope() {
    let mut scene = scene_of(vec![
        boxed("hall", 1, [2000.0, 2000.0, 100.0], [300.0, 300.0, 250.0]),
        boxed("shed", 2, [2100.0, 2000.0, 100.0], [200.0, 200.0, 150.0]),
    ]);
    // 10 per cent up to the east.
    scene.ground = ground_of(|x, _| (x * 0.1 - 100.0) as f32, None);
    let found = propose(&scene, [&[reference("hall", 1)], &[reference("shed", 2)]]);
    let variant = found.variants.first().expect("a variant");
    let moved = variant.moves.first().expect("a move");
    assert_eq!(
        found.groups.get(1).map(|g| g.ground),
        Some(GroundKind::Land)
    );
    // The shed rises or falls with the land under it.
    let rise = f64::from(moved.offset[2]);
    let expected = scene
        .ground
        .height(
            f64::from(moved.from[0] + moved.offset[0]),
            f64::from(moved.from[1] + moved.offset[1]),
        )
        .unwrap_or_default()
        - scene
            .ground
            .height(f64::from(moved.from[0]), f64::from(moved.from[1]))
            .unwrap_or_default();
    assert!((rise - expected).abs() <= 60.0, "{rise} against {expected}");
    if rise.abs() > 1.0 {
        assert!(
            variant
                .notes
                .iter()
                .all(|n| *n != VariantNote::GroundNotKnown)
        );
    }
}

#[test]
fn a_group_the_game_relies_on_stays_and_both_anchored_give_none() {
    let mut scene = harbour();
    scene.objects.get_mut(3).expect("small").anchored = true;
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    // The anchored side stays, so the big one moves.
    assert_eq!(found.moving, Some(0));
    scene.objects.first_mut().expect("big").anchored = true;
    let none = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    assert_eq!(none.none, Some(NoProposal::Anchored));
    assert!(none.variants.is_empty());
}

#[test]
fn unknown_objects_give_nothing_found() {
    let scene = harbour();
    let found = propose(
        &scene,
        [&[reference("nobody", 9)], &[reference("nobody", 8)]],
    );
    assert_eq!(found.none, Some(NoProposal::NothingFound));
}

#[test]
fn a_group_hemmed_in_has_no_free_place() {
    let mut scene = scene_of(vec![
        boxed("huge", 1, [2000.0, 2000.0, 0.0], [30000.0, 30000.0, 100.0]),
        boxed("tiny", 2, [2000.0, 2000.0, 0.0], [300.0, 100.0, 80.0]),
    ]);
    scene.ground = ground_of(|_, _| -400.0, Some(0.0));
    let found = propose(&scene, [&[reference("huge", 1)], &[reference("tiny", 2)]]);
    assert_eq!(found.none, Some(NoProposal::NoFreePlace));
    // Every place tried stands in the huge boat.
    assert!(found.tried.total > 0);
    assert_eq!(found.tried.objects, found.tried.total);
}

#[test]
fn what_stops_the_places_is_counted() {
    let mut scene = harbour();
    // Land everywhere east: the boat may not go there.
    scene.ground = ground_of(|x, _| if x > 2500.0 { 300.0 } else { -400.0 }, Some(0.0));
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    assert!(found.tried.total >= found.tried.ground + found.tried.objects + found.tried.ways);
    assert!(found.tried.ground > 0, "{:?}", found.tried);
    assert!(!found.variants.is_empty());
}

#[test]
fn doors_keep_their_space_free() {
    let mut scene = scene_of(vec![
        boxed("a", 1, [2000.0, 2000.0, 0.0], [400.0, 400.0, 300.0]),
        boxed("b", 2, [2150.0, 2000.0, 0.0], [300.0, 300.0, 250.0]),
        boxed("door", 3, [2600.0, 2000.0, 0.0], [20.0, 100.0, 200.0]),
    ]);
    scene.objects.get_mut(2).expect("door").kind = Some(BaseKind::Door);
    scene.ground = ground_of(|_, _| 0.0, None);
    let found = propose(&scene, [&[reference("a", 1)], &[reference("b", 2)]]);
    let door = body_of(scene.objects.get(2).expect("door"));
    assert!(!found.variants.is_empty());
    for variant in &found.variants {
        for moved in &variant.moves {
            let object = scene
                .objects
                .iter()
                .find(|o| o.id == moved.object)
                .expect("object");
            let mut shifted = object.clone();
            shifted.position = [
                object.position[0] + f64::from(moved.offset[0]),
                object.position[1] + f64::from(moved.offset[1]),
                object.position[2] + f64::from(moved.offset[2]),
            ];
            shifted.rotation[2] += f64::from(moved.turn).to_radians();
            let obb = body_of(&shifted).obb;
            assert!(obb.depth(&door.obb.grown(DOOR_CLEARANCE, 0.0)) <= 8.0);
        }
    }
}

/// Two thin pillars, 300 apart: an arch whose box is full of air.
fn arch_mesh() -> ModelMesh {
    let pillar = |x: i32| -> Vec<[i32; 3]> {
        vec![
            [x - 10, -150, 0],
            [x + 10, -150, 0],
            [x + 10, 150, 0],
            [x - 10, 150, 0],
            [x - 10, -150, 100],
            [x + 10, -150, 100],
            [x + 10, 150, 100],
            [x - 10, 150, 100],
        ]
    };
    let mut points = pillar(-140);
    points.extend(pillar(140));
    let cube = cube_mesh(1.0, 1.0).triangles;
    let triangles = cube
        .iter()
        .copied()
        .chain(cube.iter().map(|[a, b, c]| [a + 8, b + 8, c + 8]))
        .collect();
    ModelMesh {
        points,
        triangles,
        collision: None,
    }
}

#[test]
fn where_the_models_do_not_meet_the_boxes_do_not_decide() {
    let arch: &'static ModelMesh = Box::leak(Box::new(arch_mesh()));
    let small: &'static ModelMesh = Box::leak(Box::new(cube_mesh(20.0, 40.0)));
    let build = |with_models: bool| {
        let mut scene = scene_of(vec![
            boxed("arch", 1, [2000.0, 2000.0, 0.0], [300.0, 300.0, 100.0]),
            boxed("tiny", 2, [2000.0, 2000.0, 0.0], [40.0, 40.0, 40.0]),
        ]);
        scene.ground = ground_of(|_, _| 0.0, None);
        if with_models {
            scene.objects.get_mut(0).expect("arch").mesh = Some(arch);
            scene.objects.get_mut(1).expect("tiny").mesh = Some(small);
        }
        scene
    };
    let sides = [&[reference("arch", 1)][..], &[reference("tiny", 2)][..]];
    let boxes = propose(&build(false), sides);
    let models = propose(&build(true), sides);
    let near = |found: &SeparationProposals| found.variants.first().map(|v| v.distance);
    // By the boxes alone the small thing has to leave the arch; by the
    // models it may stand between the pillars.
    assert!(
        near(&boxes).is_some_and(|distance| distance >= 150),
        "{boxes:?}"
    );
    assert!(
        near(&models).is_some_and(|distance| distance <= 100),
        "{models:?}"
    );
}

#[test]
fn the_same_scene_gives_the_same_proposal() {
    let scene = harbour();
    let sides = [&[reference("big", 1)][..], &[reference("small", 4)][..]];
    assert_eq!(propose(&scene, sides), propose(&scene, sides));
}

mod never_panics {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn any_scene_gives_a_proposal_or_a_reason(
            things in proptest::collection::vec(
                (0u32..3, -5000.0f64..9000.0, -5000.0f64..9000.0, -500.0f64..500.0,
                 1.0f64..900.0, 1.0f64..900.0, 1.0f64..400.0, -7.0f64..7.0, 0.0f64..3.0),
                0..8,
            ),
            water in proptest::option::of(-100.0f32..100.0),
        ) {
            let objects: Vec<SceneObject<'static>> = things
                .iter()
                .enumerate()
                .map(|(at, (owner, x, y, z, w, d, h, turn, scale))| {
                    let mut object = boxed(
                        &format!("mod{owner}"),
                        u32::try_from(at).unwrap_or_default(),
                        [*x, *y, *z],
                        [*w, *d, *h],
                    );
                    object.rotation = [0.0, 0.0, *turn];
                    object.scale = *scale;
                    object
                })
                .collect();
            let mut scene = scene_of(objects);
            scene.ground = ground_of(|x, y| ((x + y) / 50.0) as f32, water);
            let first: Vec<ObjectRef> = scene.objects.iter().take(1).map(|o| o.id.clone()).collect();
            let second: Vec<ObjectRef> = scene.objects.iter().skip(1).take(1).map(|o| o.id.clone()).collect();
            let found = propose(&scene, [&first, &second]);
            prop_assert!(found.variants.is_empty() == found.moving.is_none());
            prop_assert!(found.variants.len() <= MOST_VARIANTS);
        }
    }
}

/// A mesh of the box `boxed` makes, kept for the whole run.
fn cuboid(size: [f64; 3]) -> &'static ModelMesh {
    #[allow(clippy::cast_possible_truncation)]
    let (w, d, t) = (
        (size[0] / 2.0) as i32,
        (size[1] / 2.0) as i32,
        size[2] as i32,
    );
    let mesh = cube_mesh(1.0, 1.0);
    let points: Vec<[i32; 3]> = mesh
        .points
        .iter()
        .map(|[x, y, z]| [x * w, y * d, *z * t])
        .collect();
    Box::leak(Box::new(ModelMesh {
        points: points.clone(),
        triangles: mesh.triangles.clone(),
        collision: Some(CollisionMesh {
            points,
            triangles: mesh.triangles.clone(),
        }),
    }))
}

fn thing(local_id: u32, position: [f64; 3]) -> Carryable {
    Carryable {
        id: reference("spot", local_id),
        position,
        heading: 0.0,
        links: Vec::new(),
    }
}

#[test]
fn what_stands_on_the_moved_boat_goes_with_it() {
    let mut scene = harbour();
    for (at, size) in [(0, [700.0, 160.0, 100.0]), (3, [300.0, 120.0, 80.0])] {
        if let Some(object) = scene.objects.get_mut(at) {
            object.mesh = Some(cuboid(size));
        }
    }
    scene.carryables = vec![
        // A chair on the small boat's deck.
        thing(1, [2200.0, 2050.0, 80.0]),
        // A chair on the big boat's deck, over the small boat's box.
        thing(2, [2300.0, 2000.0, 100.0]),
        // A marker far off on the pier.
        thing(3, [1000.0, 2300.0, 20.0]),
        // A marker in the water beside the boat.
        thing(4, [2200.0, 2120.0, 0.0]),
    ];
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    assert_eq!(found.moving, Some(1));
    let variant = found.variants.first().expect("a variant");
    let moved: Vec<u32> = variant
        .moves
        .iter()
        .filter(|moved| moved.object.plugin == "spot.esp")
        .map(|moved| moved.object.local_id)
        .collect();
    assert_eq!(moved, vec![1], "{variant:?}");
    // It goes by the same shift and turn as the boat's own parts.
    let chair = variant
        .moves
        .iter()
        .find(|moved| moved.object.local_id == 1)
        .expect("chair");
    let deck = variant
        .moves
        .iter()
        .find(|moved| moved.object.local_id == 5)
        .expect("crate on the deck");
    assert_eq!(chair.turn, variant.turn);
    assert_eq!(chair.from, [2200, 2050, 80]);
    assert_eq!(chair.offset, deck.offset);
}

#[test]
fn a_thing_linked_to_the_boat_with_nothing_under_it_goes_with_it() {
    let mut scene = harbour();
    if let Some(object) = scene.objects.get_mut(3) {
        object.mesh = Some(cuboid([300.0, 120.0, 80.0]));
    }
    let mut spawn = thing(7, [2200.0, 2050.0, 140.0]);
    spawn.links = vec![reference("small", 4)];
    scene.carryables = vec![spawn, thing(8, [2200.0, 2050.0, 140.0])];
    let found = propose(&scene, [&[reference("big", 1)], &[reference("small", 4)]]);
    let variant = found.variants.first().expect("a variant");
    let moved: Vec<u32> = variant
        .moves
        .iter()
        .filter(|moved| moved.object.plugin == "spot.esp")
        .map(|moved| moved.object.local_id)
        .collect();
    assert_eq!(moved, vec![7]);
}

fn moved_by(
    owner: &str,
    local_id: u32,
    offset: [i32; 3],
    turn: i32,
) -> mallet_core::moves::ObjectMove {
    mallet_core::moves::ObjectMove {
        object: reference(owner, local_id),
        cell: None,
        from: [0, 0, 0],
        offset,
        turn,
        teleport: None,
        restore: None,
    }
}

/// The harbour case: a boat moved by a move that names only its parts. What
/// stands on its deck is found and goes the same way; what stands beside
/// it, on the other boat or on the pier, stays.
#[test]
fn what_a_recorded_move_left_standing_on_the_deck_is_moved_with_it() {
    let mut scene = harbour();
    for (at, size) in [(0, [700.0, 160.0, 100.0]), (3, [300.0, 120.0, 80.0])] {
        if let Some(object) = scene.objects.get_mut(at) {
            object.mesh = Some(cuboid(size));
        }
    }
    scene.carryables = vec![
        thing(1, [2200.0, 2050.0, 80.0]),
        thing(2, [2300.0, 2000.0, 100.0]),
        thing(3, [1000.0, 2300.0, 20.0]),
        thing(4, [2200.0, 2120.0, 0.0]),
    ];
    let moves = [
        moved_by("small", 4, [975, 420, 0], 0),
        moved_by("small", 5, [975, 420, 0], 0),
    ];
    let found = carried_moves(&scene, &moves);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].object, reference("spot", 1));
    assert_eq!(found[0].from, [2200, 2050, 80]);
    assert_eq!(found[0].offset, [975, 420, 0]);
    assert_eq!(found[0].turn, 0);
}

#[test]
fn a_thing_on_a_turned_deck_turns_about_the_deck() {
    let mut scene = harbour();
    if let Some(object) = scene.objects.get_mut(3) {
        object.mesh = Some(cuboid([300.0, 120.0, 80.0]));
    }
    // 100 units east of the boat's origin, on its deck.
    scene.carryables = vec![thing(1, [2300.0, 2050.0, 80.0])];
    // A quarter turn clockwise seen from above: east of the origin becomes south.
    let found = carried_moves(&scene, &[moved_by("small", 4, [10, 20, 0], 90)]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].turn, 90);
    assert_eq!(found[0].offset, [-100 + 10, -100 + 20, 0]);
}

#[test]
fn a_thing_with_a_move_of_its_own_and_a_move_that_moves_nothing_carry_nothing() {
    let mut scene = harbour();
    if let Some(object) = scene.objects.get_mut(3) {
        object.mesh = Some(cuboid([300.0, 120.0, 80.0]));
    }
    scene.carryables = vec![thing(1, [2200.0, 2050.0, 80.0])];
    // The chair was moved by hand already: its own move stands.
    let own = [
        moved_by("small", 4, [975, 420, 0], 0),
        moved_by("spot", 1, [5, 0, 0], 0),
    ];
    assert!(carried_moves(&scene, &own).is_empty());
    // A move by nothing is no move.
    assert!(carried_moves(&scene, &[moved_by("small", 4, [0, 0, 0], 360)]).is_empty());
    // Nor one of something the scene does not hold.
    assert!(carried_moves(&scene, &[moved_by("elsewhere", 99, [10, 0, 0], 0)]).is_empty());
}

#[test]
fn rings_held_to_one_distance_are_tried_once() {
    // A tiny group: every ring but the first is held to the least
    // distance, a huge one has its outer rings held to the greatest.
    for extent in [10.0, 300.0, 1_000.0, 20_000.0] {
        let found = candidates(extent);
        let mut seen: Vec<([i64; 2], i32)> = found
            .iter()
            .map(|candidate| {
                (
                    candidate.shift.map(|value| value.round() as i64),
                    candidate.degrees,
                )
            })
            .collect();
        let all = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), all, "a place twice for an extent of {extent}");
    }
    // One ring of sixteen directions and eight turns, and the turns in place.
    assert_eq!(candidates(10.0).len(), 7 + 16 * 8);
    // Nothing is lost where the rings differ.
    assert_eq!(candidates(1_000.0).len(), 7 + 9 * 16 * 8);
}
