//! Tests of the generator on small made-up worlds.

use super::*;

/// A flat quad as two triangles facing up, between the corners and at
/// `z`.
fn floor(min: [f64; 2], max: [f64; 2], z: f64) -> Vec<Tri> {
    let (a, b, c, d) = (
        [min[0], min[1], z],
        [max[0], min[1], z],
        [max[0], max[1], z],
        [min[0], max[1], z],
    );
    vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }]
}

/// A closed box with its faces turned outwards.
fn block(min: [f64; 3], max: [f64; 3]) -> Vec<Tri> {
    let p = |x: usize, y: usize, z: usize| {
        [
            if x == 0 { min[0] } else { max[0] },
            if y == 0 { min[1] } else { max[1] },
            if z == 0 { min[2] } else { max[2] },
        ]
    };
    let quad = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| {
        vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }]
    };
    let mut all = Vec::new();
    // Top, bottom, then the four sides.
    all.extend(quad(p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)));
    all.extend(quad(p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)));
    all.extend(quad(p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)));
    all.extend(quad(p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)));
    all.extend(quad(p(1, 1, 0), p(0, 1, 0), p(0, 1, 1), p(1, 1, 1)));
    all.extend(quad(p(0, 1, 0), p(0, 0, 0), p(0, 0, 1), p(0, 1, 1)));
    all
}

fn run(solids: &[Tri], min: [f64; 2], max: [f64; 2], cell_side: Option<f64>) -> Vec<RegionMesh> {
    let settings = Settings::skyrim(16.0);
    generate(
        &settings,
        &Input {
            solids,
            min,
            max,
            cell_side,
            seeds: &[],
            rooted: false,
            seams: None,
        },
    )
    .map_or_else(Vec::new, |made| made.meshes)
}

fn area(mesh: &RegionMesh) -> f64 {
    mesh.triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|corner| mesh.vertices[corner]);
            ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
        })
        .sum()
}

#[test]
fn open_ground_is_one_region_kept_away_from_the_edge_of_the_world() {
    let solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    let meshes = run(&solids, [0.0, 0.0], [1024.0, 1024.0], None);
    assert_eq!(meshes.len(), 1);
    let area = area(&meshes[0]);
    // The window is 1024 square; the margin makes the field larger and the
    // eroded floor reaches to the window's edge or beyond it.
    assert!(area > 0.9 * 1024.0 * 1024.0, "area {area}");
}

#[test]
fn a_block_leaves_a_hole_wider_than_itself_by_the_radius() {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([448.0, 448.0, 0.0], [576.0, 576.0, 300.0]));
    let meshes = run(&solids, [0.0, 0.0], [1024.0, 1024.0], None);
    // The ground, and the block's top: a plateau of its own.
    assert_eq!(meshes.len(), 2);
    let mesh = meshes
        .iter()
        .find(|mesh| mesh.vertices.iter().all(|corner| corner[2] < 20.0))
        .unwrap();
    // No triangle's middle lies within the radius of the block.
    for triangle in &mesh.triangles {
        let [a, b, c] = triangle.map(|corner| mesh.vertices[corner]);
        let (x, y) = ((a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0);
        assert!(
            x < 448.0 - 16.0 || x > 576.0 + 16.0 || y < 448.0 - 16.0 || y > 576.0 + 16.0,
            "a triangle at {x},{y} lies on the block"
        );
    }
    let free = 1024.0 * 1024.0 - 128.0 * 128.0;
    assert!(area(mesh) > 0.8 * free && area(mesh) < free);
    let top = meshes
        .iter()
        .find(|other| other.vertices.iter().all(|corner| corner[2] > 200.0))
        .unwrap();
    assert!(area(top) > 40.0 * 40.0 && area(top) < 128.0 * 128.0);
}

#[test]
fn a_deck_above_the_ground_is_a_region_of_its_own_and_a_roof_without_room_is_none() {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    // A deck 200 units up, 400 wide, thin: room below and above.
    solids.extend(block([300.0, 300.0, 196.0], [700.0, 700.0, 200.0]));
    // A low slab 60 up: the ground below has no room for a character.
    solids.extend(block([800.0, 100.0, 56.0], [1000.0, 300.0, 60.0]));
    let meshes = run(&solids, [0.0, 0.0], [1024.0, 1024.0], None);
    let decks: Vec<_> = meshes
        .iter()
        .filter(|mesh| mesh.vertices.iter().all(|corner| corner[2] > 150.0))
        .collect();
    assert_eq!(decks.len(), 1, "one deck");
    // The deck's floor is eroded by the radius at its drops.
    let deck = area(decks[0]);
    assert!(deck > 300.0 * 300.0 && deck < 400.0 * 400.0, "deck {deck}");
    // The slab (60 up, 200 by 200) is itself too low to hold paths of its
    // own beside the ground: its top is a step of 60, more than a climb.
    assert!(meshes.iter().all(|mesh| {
        mesh.vertices
            .iter()
            .all(|corner| corner[2] < 20.0 || corner[2] > 150.0 || (corner[2] - 60.0).abs() < 10.0)
    }));
}

#[test]
fn a_wall_cuts_the_region_and_paths_stop_at_a_drop() {
    // The ground, with a cliff: half of it 300 units higher.
    let mut solids = floor([0.0, 0.0], [512.0, 1024.0], 0.0);
    solids.extend(floor([512.0, 0.0], [1024.0, 1024.0], 300.0));
    let meshes = run(&solids, [0.0, 0.0], [1024.0, 1024.0], None);
    assert_eq!(meshes.len(), 2, "two floors the cliff keeps apart");
    for mesh in &meshes {
        let ledges = mesh
            .sides
            .iter()
            .flatten()
            .filter(|side| **side == Side::Ledge)
            .count();
        assert!(ledges > 0, "edges at the drop are ledges");
    }
}

#[allow(clippy::cast_possible_truncation)]
#[test]
fn cells_are_cut_at_their_border_with_the_same_corners_on_both_sides() {
    let solids = floor([0.0, 0.0], [8192.0, 4096.0], 0.0);
    let meshes = run(&solids, [0.0, 0.0], [8192.0, 4096.0], Some(4096.0));
    assert_eq!(meshes.len(), 2);
    let cells: Vec<_> = meshes.iter().map(|mesh| mesh.cell).collect();
    assert!(cells.contains(&(0, 0)) && cells.contains(&(1, 0)));
    let border = |mesh: &RegionMesh, x: f64| -> Vec<i64> {
        let mut ys: Vec<i64> = mesh
            .vertices
            .iter()
            .filter(|corner| (corner[0] - x).abs() < 1e-6)
            .map(|corner| corner[1].round() as i64)
            .collect();
        ys.sort_unstable();
        ys.dedup();
        ys
    };
    let west = meshes.iter().find(|mesh| mesh.cell == (0, 0)).unwrap();
    let east = meshes.iter().find(|mesh| mesh.cell == (1, 0)).unwrap();
    let (a, b) = (border(west, 4096.0), border(east, 4096.0));
    assert!(a.len() > 4);
    assert_eq!(a, b);
    // Portals lead to the other cell.
    assert!(
        west.sides
            .iter()
            .flatten()
            .any(|side| matches!(side, Side::Portal(_)))
    );
}

#[test]
fn small_islands_are_dropped_unless_a_seed_stands_on_them() {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    // A pillar 64 wide and 100 high: its top is a floor too small to keep.
    solids.extend(block([100.0, 100.0, 0.0], [164.0, 164.0, 100.0]));
    let settings = Settings::skyrim(8.0);
    let made = |seeds: &[[f64; 3]]| {
        generate(
            &settings,
            &Input {
                solids: &solids,
                min: [0.0, 0.0],
                max: [1024.0, 1024.0],
                cell_side: None,
                seeds,
                rooted: false,
                seams: None,
            },
        )
        .unwrap()
        .meshes
    };
    assert_eq!(made(&[]).len(), 1);
    assert_eq!(made(&[[132.0, 132.0, 100.0]]).len(), 2);
}

mod never_panics {
    use proptest::prelude::*;

    use super::*;

    fn point() -> impl Strategy<Value = [f64; 3]> {
        (-100.0f64..700.0, -100.0f64..700.0, -50.0f64..400.0).prop_map(|(x, y, z)| [x, y, z])
    }

    proptest! {
        #[test]
        fn on_any_soup_of_triangles(
            corners in prop::collection::vec([point(), point(), point()], 0..40),
            seed in prop::collection::vec(point(), 0..3),
            side in prop::option::of(Just(256.0f64)),
        ) {
            let mut solids = floor([0.0, 0.0], [512.0, 512.0], 0.0);
            solids.extend(corners.into_iter().map(|corners| Tri { corners }));
            let settings = Settings::skyrim(16.0);
            let made = generate(
                &settings,
                &Input {
                    solids: &solids,
                    min: [0.0, 0.0],
                    max: [512.0, 512.0],
                    cell_side: side,
                    seeds: &seed,
                    rooted: false,
                    seams: None,
                },
            );
            if let Some(made) = made {
                for mesh in &made.meshes {
                    for triangle in &mesh.triangles {
                        for corner in triangle {
                            prop_assert!(mesh.vertices.get(*corner).is_some());
                        }
                    }
                    prop_assert_eq!(mesh.triangles.len(), mesh.sides.len());
                    for vertex in &mesh.vertices {
                        prop_assert!(vertex.iter().all(|value| value.is_finite()));
                    }
                }
            }
        }
    }
}
