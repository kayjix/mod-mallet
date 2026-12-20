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
    run_rooted(solids, min, max, cell_side, false)
}

/// As [`run`], for paths made from nothing (`rooted`) or not.
fn run_rooted(
    solids: &[Tri],
    min: [f64; 2],
    max: [f64; 2],
    cell_side: Option<f64>,
    rooted: bool,
) -> Vec<RegionMesh> {
    let settings = Settings::skyrim(16.0);
    generate(
        &settings,
        &Input {
            solids,
            min,
            max,
            cell_side,
            seeds: &[],
            rooted,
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

/// A flight of steps climbing east from `x0` at the foot (height `z0`) to
/// `z1`, `rise` per step, each `run` deep, `width` wide from `y0`: solid
/// blocks from the ground up to the tread.
fn stairs(x0: f64, y0: f64, width: f64, z0: f64, z1: f64, rise: f64, run: f64) -> Vec<Tri> {
    let mut solids = Vec::new();
    let mut step = 1.0;
    while z0 + step * rise <= z1 + 1e-9 {
        let x = x0 + (step - 1.0) * run;
        solids.extend(block([x, y0, 0.0], [x + run, y0 + width, z0 + step * rise]));
        step += 1.0;
    }
    solids
}

/// Whether the point `at` lies in the triangle `corners`, seen from above.
fn contains(corners: [[f64; 3]; 3], at: [f64; 2]) -> bool {
    let side =
        |p: [f64; 3], q: [f64; 3]| (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0]);
    let signs = [
        side(corners[0], corners[1]),
        side(corners[1], corners[2]),
        side(corners[2], corners[0]),
    ];
    signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0)
}

/// The least and greatest height of a mesh's corners.
fn heights(mesh: &RegionMesh) -> (f64, f64) {
    mesh.vertices
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), corner| {
            (low.min(corner[2]), high.max(corner[2]))
        })
}

/// A tower of a solid base 160 high with a platform on it and steps up to
/// the platform: the platform gets paths of its own height and the steps
/// are read as a slope between it and the ground.
#[test]
fn a_platform_on_a_tower_is_reached_by_its_steps_as_a_slope() {
    let mut solids = floor([0.0, 0.0], [1536.0, 1024.0], 0.0);
    // The base and its platform, 160 up, 512 by 512.
    solids.extend(block([768.0, 256.0, 0.0], [1280.0, 768.0, 160.0]));
    // Steps of 16 by 32 up to it, 256 wide, along its west side.
    solids.extend(stairs(448.0, 384.0, 256.0, 0.0, 160.0, 16.0, 32.0));
    let meshes = run(&solids, [0.0, 0.0], [1536.0, 1024.0], None);
    // The ground and the platform are one region: the steps join them.
    let joined: Vec<_> = meshes
        .iter()
        .filter(|mesh| {
            let (low, high) = heights(mesh);
            low < 10.0 && high > 150.0
        })
        .collect();
    assert_eq!(joined.len(), 1, "one net over ground, steps and platform");
    // Along the steps the corners climb: heights between the two levels.
    let between = joined[0]
        .vertices
        .iter()
        .filter(|corner| {
            corner[0] > 460.0 && corner[0] < 700.0 && corner[2] > 20.0 && corner[2] < 140.0
        })
        .count();
    assert!(between > 0, "the steps hold their heights");
    // Nothing is laid on the base's walls.
    for triangle in &joined[0].triangles {
        let [a, b, c] = triangle.map(|corner| joined[0].vertices[corner]);
        let (x, y, z) = (
            (a[0] + b[0] + c[0]) / 3.0,
            (a[1] + b[1] + c[1]) / 3.0,
            (a[2] + b[2] + c[2]) / 3.0,
        );
        if x > 740.0 && x < 1300.0 && y > 280.0 && y < 740.0 {
            assert!(z > 150.0, "a triangle at {x},{y},{z} lies inside the base");
        }
    }
}

/// A platform too high to step onto and no steps: its own region, not
/// joined to the ground.
#[test]
fn a_platform_without_steps_is_a_level_of_its_own() {
    let mut solids = floor([0.0, 0.0], [1536.0, 1024.0], 0.0);
    solids.extend(block([768.0, 256.0, 0.0], [1280.0, 768.0, 160.0]));
    let meshes = run(&solids, [0.0, 0.0], [1536.0, 1024.0], None);
    let platforms = meshes.iter().filter(|mesh| heights(mesh).0 > 150.0).count();
    assert_eq!(platforms, 1, "the platform is a level of its own");
    assert!(meshes.iter().all(|mesh| {
        let (low, high) = heights(mesh);
        high - low < 10.0
    }));
}

/// Two storeys: a floor slab 200 up over half the ground, steps up to it from
/// outside, and room under it: both levels get paths.
#[test]
fn a_tower_with_an_upper_floor_has_paths_on_every_level() {
    let mut solids = floor([0.0, 0.0], [1536.0, 1024.0], 0.0);
    // The upper floor: a slab, 8 thick, 200 up, 640 by 512.
    solids.extend(block([640.0, 256.0, 192.0], [1280.0, 768.0, 200.0]));
    // Steps up to it from the south, 12 high.
    solids.extend(stairs(320.0, 384.0, 256.0, 0.0, 200.0, 20.0, 32.0));
    let meshes = run(&solids, [0.0, 0.0], [1536.0, 1024.0], None);
    let on = |low: f64, high: f64| {
        meshes
            .iter()
            .any(|mesh| mesh.vertices.iter().any(|c| c[2] > low && c[2] < high))
    };
    assert!(on(190.0, 210.0), "paths on the upper floor");
    // Under the slab the ground has room (192 up): paths there too.
    let under = meshes.iter().any(|mesh| {
        mesh.triangles.iter().any(|triangle| {
            let [a, b, c] = triangle.map(|corner| mesh.vertices[corner]);
            contains([a, b, c], [950.0, 500.0]) && (a[2] + b[2] + c[2]) / 3.0 < 10.0
        })
    });
    assert!(under, "paths on the ground under the upper floor");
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

/// The meshes reached from the mesh `start` by walking over the triangles
/// of a region and over the portals that lead from one region to the next
/// (a stair between two floors).
fn net_of(meshes: &[RegionMesh], start: usize) -> std::collections::BTreeSet<usize> {
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(number) = queue.pop() {
        let Some(mesh) = meshes.get(number) else {
            continue;
        };
        for side in mesh.sides.iter().flatten() {
            if let Side::Portal(region) = side
                && let Some(other) = meshes
                    .iter()
                    .position(|other| other.region == *region && other.cell == mesh.cell)
                && seen.insert(other)
            {
                queue.push(other);
            }
        }
    }
    seen
}

/// The height of the triangle `corners` over the point `at`.
fn height_at(corners: [[f64; 3]; 3], at: [f64; 2]) -> f64 {
    let [a, b, c] = corners;
    let total = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if total.abs() < 1e-9 {
        return a[2];
    }
    let v = ((at[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (at[1] - a[1])) / total;
    let w = ((b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1])) / total;
    a[2] * (1.0 - v - w) + b[2] * v + c[2] * w
}

/// The number of the mesh that has a triangle over `at` (seen from above)
/// at about `z`.
fn mesh_at(meshes: &[RegionMesh], at: [f64; 2], z: f64) -> Option<usize> {
    meshes.iter().position(|mesh| {
        mesh.triangles.iter().any(|triangle| {
            let corners = triangle.map(|corner| mesh.vertices[corner]);
            contains(corners, at) && (height_at(corners, at) - z).abs() < 30.0
        })
    })
}

/// Whether no triangle of the mesh is steeper than `degrees`: a stair read as a
/// slope is no steeper than a character walks.
fn slope_within(mesh: &RegionMesh, degrees: f64) -> bool {
    mesh.triangles.iter().all(|triangle| {
        let [a, b, c] = triangle.map(|corner| mesh.vertices[corner]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = normal.iter().map(|part| part * part).sum::<f64>().sqrt();
        let steep = (normal[2].abs() / length).acos().to_degrees();
        if steep > degrees {
            eprintln!("STEEP {steep} at {a:?} {b:?} {c:?}");
        }
        length < 1e-9 || (normal[2].abs() / length).acos().to_degrees() <= degrees
    })
}

/// A hall with a floor above half of it and a flight of steps inside, from
/// the ground floor up to the upper floor: both floors have paths, the
/// steps join them where a character steps from one onto the other, and no
/// step is higher than a climb.
fn interior_stair(rooted: bool) {
    let mut solids = floor([0.0, 0.0], [1536.0, 1024.0], 0.0);
    // The upper floor: a slab 8 thick with its top 256 up, over the east
    // third of the hall.
    solids.extend(block([1024.0, 0.0, 248.0], [1536.0, 1024.0, 256.0]));
    // The flight climbs east along the south side, 16 a step, to meet it.
    solids.extend(stairs(512.0, 128.0, 192.0, 0.0, 256.0, 16.0, 32.0));
    let meshes = run_rooted(&solids, [0.0, 0.0], [1536.0, 1024.0], None, rooted);
    let ground = mesh_at(&meshes, [300.0, 500.0], 0.0).expect("paths on the ground floor");
    let under = mesh_at(&meshes, [1280.0, 500.0], 0.0).expect("paths under the upper floor");
    let upper = mesh_at(&meshes, [1280.0, 500.0], 256.0).expect("paths on the upper floor");
    assert_ne!(under, upper, "two levels over each other are two regions");
    let net = net_of(&meshes, ground);
    assert!(
        net.contains(&upper),
        "the stair leads up to the upper floor"
    );
    assert!(
        net.contains(&under),
        "and the floor under it is reached too"
    );
    // The stair itself is read as a slope that holds the heights between.
    let climbing = meshes
        .iter()
        .flat_map(|mesh| mesh.vertices.iter())
        .filter(|corner| {
            corner[0] > 540.0 && corner[0] < 1000.0 && corner[2] > 30.0 && corner[2] < 230.0
        })
        .count();
    assert!(climbing > 0, "the steps hold their heights");
    for number in &net {
        assert!(
            slope_within(&meshes[*number], 45.0),
            "no triangle is steeper than a climb allows"
        );
    }
}

/// A tower with a square stair of four flights around a core, one turn, up
/// to a landing 640 high: paths at every height of the turn, one net from
/// the foot to the landing, nothing laid inside the walls or the core.
fn spiral_stair(rooted: bool) {
    let mut solids = floor([-256.0, -256.0], [768.0, 768.0], 0.0);
    // Walls 32 thick and 1,000 high around a 512 square tower, and a core
    // 192 square in the middle.
    // The south wall has a doorway 128 wide into a hall on the ground, where
    // the first flight begins.
    solids.extend(block([0.0, 0.0, 0.0], [32.0, 32.0, 1000.0]));
    solids.extend(block([160.0, 0.0, 0.0], [512.0, 32.0, 1000.0]));
    solids.extend(block([0.0, 480.0, 0.0], [512.0, 512.0, 1000.0]));
    solids.extend(block([0.0, 32.0, 0.0], [32.0, 480.0, 1000.0]));
    solids.extend(block([480.0, 32.0, 0.0], [512.0, 480.0, 1000.0]));
    solids.extend(block([160.0, 160.0, 0.0], [352.0, 352.0, 1000.0]));
    // A flight of steps 16 high and 32 deep each, 128 wide, from `from` in
    // `direction`, `count` steps, the first one `rise` above `start`.
    let flight = |from: [f64; 2], direction: [f64; 2], count: u32, start: f64| {
        let mut steps = Vec::new();
        for step in 0..count {
            let along = f64::from(step) * 32.0;
            let (x, y) = (
                from[0] + direction[0] * along,
                from[1] + direction[1] * along,
            );
            let top = start + f64::from(step + 1) * 16.0;
            let (x0, x1) = if direction[0] == 0.0 {
                (from[0], from[0] + 128.0)
            } else {
                (
                    x.min(x + direction[0] * 32.0),
                    x.max(x + direction[0] * 32.0),
                )
            };
            let (y0, y1) = if direction[1] == 0.0 {
                (from[1], from[1] + 128.0)
            } else {
                (
                    y.min(y + direction[1] * 32.0),
                    y.max(y + direction[1] * 32.0),
                )
            };
            steps.extend(block([x0, y0, 0.0], [x1, y1, top]));
        }
        steps
    };
    // Four legs around the core with a landing at each corner: six steps
    // east along the south, a landing, six north along the east, a landing,
    // six west along the north, a landing, six south along the west.
    solids.extend(flight([160.0, 32.0], [1.0, 0.0], 6, 0.0));
    solids.extend(block([352.0, 32.0, 0.0], [480.0, 160.0, 112.0]));
    solids.extend(flight([352.0, 160.0], [0.0, 1.0], 6, 112.0));
    solids.extend(block([352.0, 352.0, 0.0], [480.0, 480.0, 224.0]));
    solids.extend(flight([352.0, 352.0], [-1.0, 0.0], 6, 224.0));
    solids.extend(block([32.0, 352.0, 0.0], [160.0, 480.0, 336.0]));
    solids.extend(flight([32.0, 352.0], [0.0, -1.0], 6, 336.0));
    let meshes = run_rooted(&solids, [-256.0, -256.0], [768.0, 768.0], None, rooted);
    let foot = mesh_at(&meshes, [-100.0, 256.0], 0.0).expect("paths at the foot of the tower");
    let net = net_of(&meshes, foot);
    // Paths on every level of the turn, in the ring between wall and core.
    for (at, z) in [
        ([250.0, 96.0], 48.0),
        ([416.0, 250.0], 160.0),
        ([250.0, 416.0], 288.0),
        ([96.0, 250.0], 400.0),
    ] {
        let found = mesh_at(&meshes, at, z);
        assert!(
            found.is_some_and(|mesh| net.contains(&mesh)),
            "{at:?} at {z}: {found:?}"
        );
    }
    for number in &net {
        assert!(
            slope_within(&meshes[*number], 45.0),
            "no triangle is steeper than a climb allows"
        );
    }
    // Nothing reached from the foot is laid inside the core (the hollow of a
    // closed box is a pocket nobody gets into, and its top is a roof of its
    // own).
    for mesh in net.iter().map(|number| &meshes[*number]) {
        for triangle in &mesh.triangles {
            let corners = triangle.map(|corner| mesh.vertices[corner]);
            if corners[0][2] > 900.0 {
                continue;
            }
            let (x, y) = (
                (corners[0][0] + corners[1][0] + corners[2][0]) / 3.0,
                (corners[0][1] + corners[1][1] + corners[2][1]) / 3.0,
            );
            assert!(
                !(x > 200.0 && x < 312.0 && y > 200.0 && y < 312.0),
                "a triangle in the core at {x},{y}: {corners:?}"
            );
        }
    }
}

/// The hall of [`interior_stair`]: a floor above part of it and a flight
/// of steps up to it.
fn hall_with_a_stair() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1536.0, 1024.0], 0.0);
    solids.extend(block([1024.0, 0.0, 248.0], [1536.0, 1024.0, 256.0]));
    solids.extend(stairs(512.0, 128.0, 192.0, 0.0, 256.0, 16.0, 32.0));
    solids
}

fn generated(solids: &[Tri], max: [f64; 2], rooted: bool) -> Generated {
    generate(
        &Settings::skyrim(16.0),
        &Input {
            solids,
            min: [0.0, 0.0],
            max,
            cell_side: None,
            seeds: &[],
            rooted,
            seams: None,
        },
    )
    .unwrap()
}

/// A guard against an order taken from somewhere that differs between two
/// calls. It cannot catch an order taken from a hash map: the generator's
/// maps (`crate::stable`) start with the same keys on every run, and all
/// calls here are in one process. The tests that can are those of the hand
/// edits and of what a cut leaves (`path_edits_tests.rs`, `path_repair.rs`),
/// whose maps start with other keys each time.
#[test]
fn the_same_ground_gives_the_same_paths_on_every_run() {
    let solids = hall_with_a_stair();
    for rooted in [false, true] {
        let first = generated(&solids, [1536.0, 1024.0], rooted);
        for _ in 0..3 {
            let again = generated(&solids, [1536.0, 1024.0], rooted);
            assert_eq!(again.meshes, first.meshes);
            assert_eq!(again.unkept, first.unkept);
            assert_eq!(again.stats, first.stats);
        }
    }
}

#[test]
fn an_outline_the_net_cannot_follow_is_counted_and_open_ground_has_none() {
    // One floor: every edge of its outline is in the net.
    let open = generated(
        &floor([0.0, 0.0], [1024.0, 1024.0], 0.0),
        [1024.0, 1024.0],
        false,
    );
    assert!(!open.failed);
    assert_eq!(open.unkept, 0);
    // A floor over another: seen from above their outlines cross, and the
    // net of a region that runs under itself cannot have both edges.
    let stair = generated(&hall_with_a_stair(), [1536.0, 1024.0], false);
    assert!(!stair.failed);
    assert!(stair.unkept > 0, "the edges that were not kept are told");
}

#[test]
fn an_interior_stair_joins_the_floors_of_two_levels() {
    interior_stair(false);
}

#[test]
fn an_interior_stair_stays_in_paths_made_from_nothing() {
    interior_stair(true);
}

#[test]
fn a_spiral_stair_in_a_tower_is_one_net_from_the_foot_to_the_landing() {
    spiral_stair(false);
}

#[test]
fn a_spiral_stair_stays_in_paths_made_from_nothing() {
    spiral_stair(true);
}

/// A ramp rising `slope` degrees from `x0` over `length`, as the pieces of
/// the land's grid (`land`: 128 unit squares in halves) or as one quad with
/// its corners on the same grid.
fn ramp(x0: f64, length: f64, width: f64, slope: f64, land: bool) -> Vec<Tri> {
    let z = |x: f64| (x - x0) * slope.to_radians().tan();
    if !land {
        let (a, b, c, d) = (
            [x0, 0.0, 0.0],
            [x0 + length, 0.0, z(x0 + length)],
            [x0 + length, width, z(x0 + length)],
            [x0, width, 0.0],
        );
        return vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }];
    }
    let mut all = Vec::new();
    let mut x = x0;
    while x < x0 + length - 1.0 {
        let mut y = 0.0;
        while y < width - 1.0 {
            let (a, b, c, d) = (
                [x, y, z(x)],
                [x + 128.0, y, z(x + 128.0)],
                [x + 128.0, y + 128.0, z(x + 128.0)],
                [x, y + 128.0, z(x)],
            );
            all.push(Tri { corners: [a, b, c] });
            all.push(Tri { corners: [a, c, d] });
            y += 128.0;
        }
        x += 128.0;
    }
    all
}

#[test]
fn land_steeper_than_36_degrees_is_no_floor_but_a_model_ramp_of_40_degrees_is() {
    for (land, nets) in [(true, 2), (false, 1)] {
        let top = 512.0 * 40f64.to_radians().tan();
        let mut solids = floor([0.0, 0.0], [512.0, 1024.0], 0.0);
        solids.extend(ramp(512.0, 512.0, 1024.0, 40.0, land));
        solids.extend(floor([1024.0, 0.0], [1536.0, 1024.0], top));
        let meshes = run(&solids, [0.0, 0.0], [1536.0, 1024.0], None);
        assert_eq!(meshes.len(), nets, "land: {land}");
    }
}

#[test]
fn only_half_squares_of_the_grid_are_land() {
    let grid = 128.0;
    let half = [[0.0, 0.0, 5.0], [128.0, 0.0, 9.0], [128.0, 128.0, 3.0]];
    assert!(raster::is_land(&half, grid));
    // On the grid but larger, or not a half square: models.
    let large = [[0.0, 0.0, 0.0], [256.0, 0.0, 0.0], [256.0, 256.0, 0.0]];
    assert!(!raster::is_land(&large, grid));
    let thin = [[0.0, 0.0, 0.0], [128.0, 0.0, 0.0], [128.0, 256.0, 0.0]];
    assert!(!raster::is_land(&thin, grid));
    let off = [[1.0, 0.0, 0.0], [129.0, 0.0, 0.0], [129.0, 128.0, 0.0]];
    assert!(!raster::is_land(&off, grid));
    assert!(!raster::is_land(&half, 0.0));
}

#[test]
fn a_patch_under_the_least_area_is_left_out_of_paths_made_from_nothing() {
    // A plateau of about 60 floors: more than the 24 a region needs, fewer
    // than the 100 of 25,600 square units.
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([700.0, 700.0, 0.0], [876.0, 876.0, 300.0]));
    let high = |meshes: &[RegionMesh]| {
        meshes
            .iter()
            .filter(|mesh| mesh.vertices.iter().all(|corner| corner[2] > 200.0))
            .count()
    };
    let kept = run_rooted(&solids, [0.0, 0.0], [1024.0, 1024.0], None, false);
    assert_eq!(high(&kept), 1);
    let made = generate(
        &Settings::skyrim(16.0),
        &Input {
            solids: &solids,
            min: [0.0, 0.0],
            max: [1024.0, 1024.0],
            cell_side: None,
            seeds: &[[100.0, 100.0, 0.0]],
            rooted: true,
            seams: None,
        },
    )
    .unwrap();
    assert_eq!(high(&made.meshes), 0);
    assert_eq!(made.meshes.len(), 1);
}

/// A house on open ground: four walls and a roof over a hollow 640 square,
/// 300 high. Nobody gets in (the doorway is not made).
fn closed_house() -> Vec<Tri> {
    house_of_height(300.0)
}

/// As [`closed_house`], with walls `high` units high and the roof on them.
fn house_of_height(high: f64) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [2048.0, 2048.0], 0.0);
    solids.extend(block([700.0, 700.0, 0.0], [716.0, 1340.0, high]));
    solids.extend(block([1324.0, 700.0, 0.0], [1340.0, 1340.0, high]));
    solids.extend(block([716.0, 700.0, 0.0], [1324.0, 716.0, high]));
    solids.extend(block([716.0, 1324.0, 0.0], [1324.0, 1340.0, high]));
    solids.extend(block([700.0, 700.0, high], [1340.0, 1340.0, high + 8.0]));
    solids
}

/// The meshes lying on the ground inside the house.
fn hollow(meshes: &[RegionMesh]) -> usize {
    meshes
        .iter()
        .filter(|mesh| {
            mesh.vertices
                .iter()
                .all(|corner| corner[2] < 20.0 && corner[0] > 716.0 && corner[0] < 1324.0)
                && mesh
                    .vertices
                    .iter()
                    .all(|corner| corner[1] > 716.0 && corner[1] < 1324.0)
        })
        .count()
}

#[test]
fn the_hollow_of_a_closed_house_is_left_out_of_paths_made_from_nothing() {
    let solids = closed_house();
    let window = ([0.0, 0.0], [2048.0, 2048.0]);
    let kept = run_rooted(&solids, window.0, window.1, None, false);
    assert_eq!(hollow(&kept), 1, "a join keeps the floor under the roof");
    let made = run_rooted(&solids, window.0, window.1, Some(4096.0), true);
    assert_eq!(hollow(&made), 0, "nobody reaches it from nothing");
    assert!(
        made.iter()
            .any(|mesh| mesh.vertices.iter().all(|corner| corner[2] < 20.0)),
        "the ground around it stays"
    );
}

#[test]
fn a_door_standing_in_the_hollow_keeps_it() {
    let solids = closed_house();
    let made = generate(
        &Settings::skyrim(16.0),
        &Input {
            solids: &solids,
            min: [0.0, 0.0],
            max: [2048.0, 2048.0],
            cell_side: None,
            seeds: &[[1020.0, 1020.0, 0.0]],
            rooted: true,
            seams: None,
        },
    )
    .unwrap();
    assert_eq!(hollow(&made.meshes), 1);
}

/// Two rooms of open ground with a thin wall between them and a doorway
/// `gap` wide in it, made with columns of 8 units.
fn two_rooms(gap: f64) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    let (low, high) = (512.0 - gap / 2.0, 512.0 + gap / 2.0);
    solids.extend(block([508.0, 0.0, 0.0], [516.0, low, 300.0]));
    solids.extend(block([508.0, high, 0.0], [516.0, 1024.0, 300.0]));
    solids
}

fn rooms_joined(gap: f64) -> bool {
    rooms_joined_rooted(gap, true)
}

fn rooms_joined_rooted(gap: f64, rooted: bool) -> bool {
    let solids = two_rooms(gap);
    let settings = Settings::skyrim(8.0);
    let meshes = generate(
        &settings,
        &Input {
            solids: &solids,
            min: [0.0, 0.0],
            max: [1024.0, 1024.0],
            cell_side: None,
            seeds: &[],
            rooted,
            seams: None,
        },
    )
    .unwrap()
    .meshes;
    let west = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the west room");
    let east = mesh_at(&meshes, [800.0, 512.0], 0.0).expect("paths in the east room");
    net_of(&meshes, west).contains(&east)
}

#[test]
fn a_doorway_as_wide_as_two_margins_still_joins_the_rooms() {
    // 48 wide: each margin (24) takes its half and no floor of its own is
    // left in it; the floors taken away there are what keeps the rooms one
    // net.
    assert!(rooms_joined(48.0));
    assert!(rooms_joined(64.0));
}

#[test]
fn a_wall_with_a_slit_nobody_fits_through_keeps_the_rooms_apart() {
    assert!(!rooms_joined(0.0));
    assert!(!rooms_joined(16.0));
}

/// Ground in the cells (256 units wide) 0 and 2 and, between them in cell 1,
/// a strip 128 wide: too small a region to keep for itself. With `far`
/// the ground of cell 2 is there and the strip joins two regions; without,
/// it only hangs from the ground of cell 0.
fn strip_between_cells(far: bool) -> Vec<RegionMesh> {
    let mut solids = floor([0.0, 0.0], [256.0, 768.0], 0.0);
    solids.extend(floor([256.0, 320.0], [512.0, 448.0], 0.0));
    if far {
        solids.extend(floor([512.0, 0.0], [768.0, 768.0], 0.0));
    }
    run_rooted(&solids, [0.0, 0.0], [768.0, 768.0], Some(256.0), true)
}

fn in_the_middle_cell(meshes: &[RegionMesh]) -> usize {
    meshes.iter().filter(|mesh| mesh.cell == (1, 1)).count()
}

#[test]
fn a_small_region_that_joins_two_larger_ones_stays() {
    let meshes = strip_between_cells(true);
    assert_eq!(in_the_middle_cell(&meshes), 1);
}

#[test]
fn a_small_region_that_hangs_from_one_larger_one_is_left_out() {
    let meshes = strip_between_cells(false);
    assert_eq!(in_the_middle_cell(&meshes), 0);
    assert!(meshes.iter().any(|mesh| mesh.cell == (0, 0)));
}

#[test]
fn a_join_leaves_the_floors_of_a_doorway_out() {
    // The bridges are for paths made from nothing; where paths exist, the
    // doors there hold the doorway.
    assert!(rooms_joined_rooted(48.0, true));
    assert!(!rooms_joined_rooted(48.0, false));
}

#[test]
fn a_roof_far_above_the_ground_does_not_make_a_hollow() {
    // Walls and roof 1,400 high leave 1,392 of room: above the 1,200 limit,
    // so the floor under it is a large region like any other (the window is
    // small so that the hollow is not under a tenth of the largest group).
    let solids = house_of_height(1400.0);
    let made = run_rooted(
        &solids,
        [500.0, 500.0],
        [1540.0, 1540.0],
        Some(4096.0),
        true,
    );
    assert_eq!(hollow(&made), 1);
}

#[test]
fn a_roof_just_under_the_limit_makes_a_hollow() {
    let solids = house_of_height(1100.0);
    let made = run_rooted(
        &solids,
        [500.0, 500.0],
        [1540.0, 1540.0],
        Some(4096.0),
        true,
    );
    assert_eq!(hollow(&made), 0);
}

#[test]
fn a_pavilion_open_on_all_sides_is_no_hollow() {
    // A roof on four posts: the ground under it is one region with the
    // open ground around it, and most of that has no roof.
    let mut solids = floor([0.0, 0.0], [2048.0, 2048.0], 0.0);
    for x in [700.0, 1324.0] {
        for y in [700.0, 1324.0] {
            solids.extend(block([x, y, 0.0], [x + 16.0, y + 16.0, 300.0]));
        }
    }
    solids.extend(block([700.0, 700.0, 300.0], [1340.0, 1340.0, 308.0]));
    let made = run_rooted(&solids, [0.0, 0.0], [2048.0, 2048.0], Some(4096.0), true);
    assert!(
        mesh_at(&made, [1020.0, 1020.0], 0.0).is_some(),
        "paths run under the pavilion"
    );
}

/// What the generator makes of `solids` over the box from `min` to `max`, in
/// columns of 8 units, for paths made from nothing, with `seeds` and the
/// settings `change` leaves.
fn made_with(
    solids: &[Tri],
    min: [f64; 2],
    max: [f64; 2],
    seeds: &[[f64; 3]],
    change: &dyn Fn(&mut Settings),
) -> Vec<RegionMesh> {
    let mut settings = Settings::skyrim(8.0);
    change(&mut settings);
    generate(
        &settings,
        &Input {
            solids,
            min,
            max,
            cell_side: None,
            seeds,
            rooted: true,
            seams: None,
        },
    )
    .unwrap()
    .meshes
}

/// Two large rooms of open ground with a wall 240 thick between them and a
/// corridor `gap` wide through it: a pocket 240 long, far more than the 96
/// units that bridges reach.
fn rooms_by_a_corridor(gap: f64) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1600.0, 1024.0], 0.0);
    let (low, high) = (512.0 - gap / 2.0, 512.0 + gap / 2.0);
    solids.extend(block([600.0, 0.0, 0.0], [840.0, low, 300.0]));
    solids.extend(block([600.0, high, 0.0], [840.0, 1024.0, 300.0]));
    solids
}

fn corridor_joins(gap: f64, change: &dyn Fn(&mut Settings)) -> bool {
    let solids = rooms_by_a_corridor(gap);
    let meshes = made_with(&solids, [0.0, 0.0], [1600.0, 1024.0], &[], change);
    let west = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the west room");
    let east = mesh_at(&meshes, [1400.0, 512.0], 0.0).expect("paths in the east room");
    net_of(&meshes, west).contains(&east)
}

#[test]
fn a_long_corridor_as_wide_as_two_margins_joins_the_rooms() {
    // Every floor of it is taken away by erosion, and the rooms keep their
    // distance from each other for 240 units: far more than a bridge reaches.
    assert!(corridor_joins(48.0, &|_| {}));
}

#[test]
fn without_the_long_way_the_rooms_of_a_long_corridor_stay_apart() {
    assert!(!corridor_joins(48.0, &|settings| settings.connect_reach = 0.0));
}

#[test]
fn a_long_slit_nobody_fits_through_keeps_the_rooms_apart() {
    assert!(!corridor_joins(16.0, &|_| {}));
    assert!(!corridor_joins(32.0, &|_| {}));
}

/// A large room, a corridor 48 wide and 240 long and at its end a room only
/// 160 by 150, walled in: too small to keep for itself.
fn room_at_the_end_of_a_corridor() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1400.0, 1024.0], 0.0);
    let wall = |min: [f64; 2], max: [f64; 2]| block([min[0], min[1], 0.0], [max[0], max[1], 300.0]);
    solids.extend(wall([600.0, 0.0], [840.0, 488.0]));
    solids.extend(wall([600.0, 536.0], [840.0, 1024.0]));
    solids.extend(wall([840.0, 0.0], [1016.0, 437.0]));
    solids.extend(wall([840.0, 587.0], [1016.0, 1024.0]));
    solids.extend(wall([1000.0, 437.0], [1016.0, 587.0]));
    solids
}

#[test]
fn a_door_in_a_small_room_down_a_long_corridor_keeps_the_room_and_joins_it() {
    let solids = room_at_the_end_of_a_corridor();
    let at = [920.0, 512.0, 0.0];
    let alone = made_with(&solids, [0.0, 0.0], [1400.0, 1024.0], &[], &|_| {});
    assert!(mesh_at(&alone, [at[0], at[1]], 0.0).is_none());
    let meshes = made_with(&solids, [0.0, 0.0], [1400.0, 1024.0], &[at], &|_| {});
    let room = mesh_at(&meshes, [at[0], at[1]], 0.0).expect("paths where the door stands");
    let hall = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the large room");
    assert!(net_of(&meshes, hall).contains(&room));
    // Left to the bridges alone, the room is an island.
    let island = made_with(&solids, [0.0, 0.0], [1400.0, 1024.0], &[at], &|settings| {
        settings.connect_reach = 0.0;
    });
    let room = mesh_at(&island, [at[0], at[1]], 0.0).expect("paths where the door stands");
    let hall = mesh_at(&island, [200.0, 512.0], 0.0).expect("paths in the large room");
    assert!(!net_of(&island, hall).contains(&room));
}

#[test]
fn a_door_on_a_platform_narrower_than_two_margins_still_has_a_floor_to_stand_on() {
    // The top of a pillar 40 wide and 200 high is eroded away entirely, and
    // the ground at its foot is more than a door's reach below.
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([480.0, 480.0, 0.0], [520.0, 520.0, 200.0]));
    let at = [500.0, 500.0, 200.0];
    let bare = made_with(&solids, [0.0, 0.0], [1024.0, 1024.0], &[], &|_| {});
    assert!(mesh_at(&bare, [at[0], at[1]], 200.0).is_none());
    let meshes = made_with(&solids, [0.0, 0.0], [1024.0, 1024.0], &[at], &|_| {});
    assert!(mesh_at(&meshes, [at[0], at[1]], 200.0).is_some());
}

#[test]
fn a_door_by_ground_that_stays_gets_no_floor_of_its_own() {
    // The pillar's top is gone, but ground that stays lies within the reach of
    // a door (160 units, 140 high) at its foot: that is the door's.
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([480.0, 480.0, 0.0], [520.0, 520.0, 60.0]));
    let at = [500.0, 500.0, 60.0];
    let alone = made_with(&solids, [0.0, 0.0], [1024.0, 1024.0], &[], &|_| {});
    let with = made_with(&solids, [0.0, 0.0], [1024.0, 1024.0], &[at], &|_| {});
    assert_eq!(alone.len(), with.len());
}

/// A spike: a pyramid `height` high on a base `width` square at `x`, `y`,
/// its sides too steep to walk on: a tree or a rock.
fn spike(x: f64, y: f64, width: f64, height: f64) -> Vec<Tri> {
    let apex = [x + width / 2.0, y + width / 2.0, height];
    let base = [
        [x, y, 0.0],
        [x + width, y, 0.0],
        [x + width, y + width, 0.0],
        [x, y + width, 0.0],
    ];
    (0..4)
        .map(|side| Tri {
            corners: [base[side], base[(side + 1) % 4], apex],
        })
        .collect()
}

/// Open ground 2,048 square with spikes 40 wide every 112 units over the
/// square from 400 to 1,100 on a side: ground between them is wide enough to
/// stay after erosion.
fn a_wood() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [2048.0, 2048.0], 0.0);
    let mut x = 400.0;
    while x < 1100.0 {
        let mut y = 400.0;
        while y < 1100.0 {
            solids.extend(spike(x, y, 40.0, 300.0));
            y += 112.0;
        }
        x += 112.0;
    }
    solids
}

#[test]
fn ground_broken_up_by_many_small_things_is_left_out_of_paths_made_from_nothing() {
    let solids = a_wood();
    let without = made_with(&solids, [0.0, 0.0], [2048.0, 2048.0], &[], &|settings| {
        settings.wood_share = 0.0;
    });
    // Between the spikes, ground stays where nothing is done about it.
    assert!(mesh_at(&without, [684.0, 684.0], 0.0).is_some());
    let meshes = made_with(&solids, [0.0, 0.0], [2048.0, 2048.0], &[], &|_| {});
    assert!(mesh_at(&meshes, [740.0, 740.0], 0.0).is_none());
    // The open ground around it is paths still.
    assert!(mesh_at(&meshes, [1700.0, 1700.0], 0.0).is_some());
    assert!(mesh_at(&meshes, [200.0, 200.0], 0.0).is_some());
}

#[test]
fn a_door_in_a_wood_keeps_the_ground_around_it() {
    let solids = a_wood();
    let door = [684.0, 684.0, 0.0];
    let meshes = made_with(&solids, [0.0, 0.0], [2048.0, 2048.0], &[door], &|_| {});
    assert!(mesh_at(&meshes, [door[0], door[1]], 0.0).is_some());
}

#[test]
fn a_few_large_things_are_no_wood() {
    // Houses 160 square (400 columns, more than any tree or rock) every 320
    // units: ground between them stays.
    let mut solids = floor([0.0, 0.0], [2048.0, 2048.0], 0.0);
    let mut x = 400.0;
    while x < 1100.0 {
        let mut y = 400.0;
        while y < 1100.0 {
            solids.extend(block([x, y, 0.0], [x + 160.0, y + 160.0, 400.0]));
            y += 320.0;
        }
        x += 320.0;
    }
    let meshes = made_with(&solids, [0.0, 0.0], [2048.0, 2048.0], &[], &|_| {});
    assert!(mesh_at(&meshes, [640.0, 640.0], 0.0).is_some());
}

/// A hall, a stairwell 48 wide and 256 long between two walls with a flight
/// of eight steps in it, and at the top of the flight a deck 128 up: the foot
/// of the stair lies in a pocket far longer than a bridge reaches.
fn stairwell(settings: &dyn Fn(&mut Settings)) -> (Vec<RegionMesh>, usize, usize) {
    let mut solids = floor([0.0, 0.0], [600.0, 1024.0], 0.0);
    solids.extend(stairs(600.0, 488.0, 48.0, 0.0, 128.0, 16.0, 32.0));
    solids.extend(block([600.0, 0.0, 0.0], [856.0, 488.0, 300.0]));
    solids.extend(block([600.0, 536.0, 0.0], [856.0, 1024.0, 300.0]));
    solids.extend(block([856.0, 0.0, 0.0], [1456.0, 1024.0, 128.0]));
    let meshes = made_with(&solids, [0.0, 0.0], [1456.0, 1024.0], &[], settings);
    let hall = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the hall");
    let deck = mesh_at(&meshes, [1200.0, 512.0], 128.0).expect("paths on the deck");
    (meshes, hall, deck)
}

#[test]
fn a_stair_whose_foot_lies_in_a_long_narrow_stairwell_joins_the_hall_and_the_deck() {
    let (meshes, hall, deck) = stairwell(&|_| {});
    assert!(net_of(&meshes, hall).contains(&deck));
    let (meshes, hall, deck) = stairwell(&|settings| settings.connect_reach = 0.0);
    assert!(!net_of(&meshes, hall).contains(&deck));
}

/// A large room, a corridor 240 long, a small walled room, a second corridor
/// 240 long and a second small room at its end.
fn two_rooms_down_a_chain() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1432.0, 1024.0], 0.0);
    let wall = |min: [f64; 2], max: [f64; 2]| block([min[0], min[1], 0.0], [max[0], max[1], 300.0]);
    solids.extend(wall([600.0, 0.0], [840.0, 488.0]));
    solids.extend(wall([600.0, 536.0], [840.0, 1024.0]));
    solids.extend(wall([840.0, 0.0], [1432.0, 437.0]));
    solids.extend(wall([840.0, 587.0], [1432.0, 1024.0]));
    solids.extend(wall([1000.0, 437.0], [1256.0, 488.0]));
    solids.extend(wall([1000.0, 536.0], [1256.0, 587.0]));
    solids.extend(wall([1416.0, 437.0], [1432.0, 587.0]));
    solids
}

#[test]
fn doors_in_two_small_rooms_one_behind_the_other_are_both_joined_to_the_net() {
    let solids = two_rooms_down_a_chain();
    let doors = [[920.0, 512.0, 0.0], [1340.0, 512.0, 0.0]];
    let meshes = made_with(&solids, [0.0, 0.0], [1432.0, 1024.0], &doors, &|_| {});
    let hall = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the large room");
    let net = net_of(&meshes, hall);
    for door in doors {
        let room = mesh_at(&meshes, [door[0], door[1]], 0.0).expect("paths where a door stands");
        assert!(
            net.contains(&room),
            "the room of the door at {} is cut off",
            door[0]
        );
    }
}

/// A hall inside: floor and a ceiling 300 up, with a few pillars.
fn a_hall() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([0.0, 0.0, 300.0], [1024.0, 1024.0, 316.0]));
    let mut x = 200.0;
    while x < 900.0 {
        let mut y = 200.0;
        while y < 900.0 {
            solids.extend(spike(x, y, 40.0, 300.0));
            y += 224.0;
        }
        x += 224.0;
    }
    solids
}

#[test]
fn a_hall_inside_is_no_roofed_hollow() {
    // Everything inside lies under a roof: the paths made
    // from nothing keep the floor all the same.
    let solids = a_hall();
    let meshes = run_rooted(&solids, [0.0, 0.0], [1024.0, 1024.0], None, true);
    assert!(mesh_at(&meshes, [150.0, 150.0], 0.0).is_some());
    assert!(mesh_at(&meshes, [312.0, 312.0], 0.0).is_some());
    // Outside the same ground under a roof is a hollow nobody reaches.
    let outside = run_rooted(&solids, [0.0, 0.0], [1024.0, 1024.0], Some(4096.0), true);
    assert!(mesh_at(&outside, [150.0, 150.0], 0.0).is_none());
}

/// Open ground with pillars close together: a wood outside, a colonnade
/// inside.
fn pillar_field() -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    let mut x = 64.0;
    while x < 960.0 {
        let mut y = 64.0;
        while y < 960.0 {
            solids.extend(spike(x, y, 56.0, 400.0));
            y += 120.0;
        }
        x += 120.0;
    }
    solids
}

#[test]
fn pillars_close_together_are_a_wood_outside_and_no_wood_inside() {
    let solids = pillar_field();
    let area_of = |meshes: &[RegionMesh]| meshes.iter().map(area).sum::<f64>();
    let outside = run_rooted(&solids, [0.0, 0.0], [1024.0, 1024.0], Some(4096.0), true);
    let inside = run_rooted(&solids, [0.0, 0.0], [1024.0, 1024.0], None, true);
    assert!(
        area_of(&inside) > area_of(&outside),
        "inside keeps the ground between the pillars: {} against {}",
        area_of(&inside),
        area_of(&outside)
    );
}

/// A large room, a corridor `width` wide and `length` long, and at its end a
/// room only 160 by 150, walled in.
fn room_down_a_corridor(width: f64, length: f64) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [1200.0 + length, 1024.0], 0.0);
    let wall = |min: [f64; 2], max: [f64; 2]| block([min[0], min[1], 0.0], [max[0], max[1], 300.0]);
    let (low, high) = (512.0 - width / 2.0, 512.0 + width / 2.0);
    let end = 600.0 + length;
    solids.extend(wall([600.0, 0.0], [end, low]));
    solids.extend(wall([600.0, high], [end, 1024.0]));
    solids.extend(wall([end, 0.0], [end + 176.0, 437.0]));
    solids.extend(wall([end, 587.0], [end + 176.0, 1024.0]));
    solids.extend(wall([end + 160.0, 437.0], [end + 176.0, 587.0]));
    solids
}

fn door_joins(width: f64, length: f64, change: &dyn Fn(&mut Settings)) -> bool {
    let solids = room_down_a_corridor(width, length);
    let at = [length + 720.0, 512.0, 0.0];
    let max = [1200.0 + length, 1024.0];
    let meshes = made_with(&solids, [0.0, 0.0], max, &[at], change);
    let room = mesh_at(&meshes, [at[0], at[1]], 0.0).expect("paths where the door stands");
    let hall = mesh_at(&meshes, [200.0, 512.0], 0.0).expect("paths in the large room");
    net_of(&meshes, hall).contains(&room)
}

#[test]
fn a_door_down_a_corridor_longer_than_a_gap_is_joined_by_the_door_reach() {
    assert!(door_joins(48.0, 640.0, &|_| {}));
    // Left to the reach for large groups, the room stays an island.
    assert!(!door_joins(48.0, 640.0, &|settings| settings.door_reach = 0.0));
}

#[test]
fn a_door_down_a_slit_nobody_fits_through_is_still_joined() {
    // Without a door, such a slit keeps the rooms apart; a door has to be
    // reached, as the game's own paths do it.
    assert!(door_joins(24.0, 240.0, &|_| {}));
    assert!(!door_joins(24.0, 240.0, &|settings| settings
        .connect_reach =
        0.0));
}

#[test]
fn a_door_in_a_wood_is_joined_to_the_open_ground_through_it() {
    let solids = a_wood();
    let door = [684.0, 684.0, 0.0];
    let meshes = made_with(&solids, [0.0, 0.0], [2048.0, 2048.0], &[door], &|_| {});
    let here = mesh_at(&meshes, [door[0], door[1]], 0.0).expect("paths where the door stands");
    let open = mesh_at(&meshes, [200.0, 200.0], 0.0).expect("paths on the open ground");
    assert!(net_of(&meshes, open).contains(&here));
}

/// What the generator makes over a platform of 600 by 600 units that the
/// paths that stay border on the east, at `edge_x`: an open edge from
/// `(edge_x, 100)` to `(edge_x, `end`)`, the old triangles lying east of it
/// (so, seen from the platform, the paths that stay are behind the edge).
fn platform_beside_an_open_edge(edge_x: f64, end: f64) -> Vec<RegionMesh> {
    platform_beside_a_raised_open_edge(edge_x, end, 0.0)
}

/// As [`platform_beside_an_open_edge`], the open edge `rise` units higher
/// than the platform (the landing of a stair ends short of the old floor).
fn platform_beside_a_raised_open_edge(edge_x: f64, end: f64, rise: f64) -> Vec<RegionMesh> {
    let solids = floor([0.0, 0.0], [600.0, 600.0], 0.0);
    let covered = |point: [f64; 3]| point[0] > edge_x;
    let points = [[edge_x, 100.0, rise], [edge_x, end, rise]];
    let segments = [(0, 1)];
    generate(
        &Settings::skyrim(16.0),
        &Input {
            solids: &solids,
            min: [-128.0, -128.0],
            max: [1024.0, 1024.0],
            cell_side: None,
            seeds: &[],
            rooted: false,
            seams: Some(&Seams {
                covered: &covered,
                points: &points,
                segments: &segments,
            }),
        },
    )
    .map_or_else(Vec::new, |made| made.meshes)
}

/// Whether some triangle has the open edge from `(x, 100)` to `(x, end)` as
/// one of its edges: the new paths join the paths that stay there.
fn lies_on_the_edge(meshes: &[RegionMesh], x: f64, end: f64) -> bool {
    let at = |vertex: [f64; 3], y: f64| (vertex[0] - x).abs() < 1.0 && (vertex[1] - y).abs() < 1.0;
    meshes.iter().any(|mesh| {
        mesh.triangles.iter().any(|triangle| {
            let corners = triangle.map(|corner| mesh.vertices[corner]);
            corners.iter().any(|a| at(*a, 100.0)) && corners.iter().any(|b| at(*b, end))
        })
    })
}

#[test]
fn the_paths_that_stay_are_joined_over_a_gap_of_a_few_columns() {
    // The platform's paths end a margin short of its edge at 600; the open
    // edge lies 20 units beyond that: a gap of about three columns.
    let meshes = platform_beside_an_open_edge(620.0, 500.0);
    assert!(lies_on_the_edge(&meshes, 620.0, 500.0), "{meshes:#?}");
}

#[test]
fn an_open_edge_whose_far_end_lies_beyond_the_ground_is_joined_too() {
    // One end of the edge is far from any floor of the platform.
    let meshes = platform_beside_an_open_edge(620.0, 1000.0);
    assert!(lies_on_the_edge(&meshes, 620.0, 1000.0), "{meshes:#?}");
}

#[test]
fn an_open_edge_far_beyond_the_ground_is_not_joined() {
    let meshes = platform_beside_an_open_edge(900.0, 500.0);
    assert_ne!(meshes.len(), 0);
    assert!(!lies_on_the_edge(&meshes, 900.0, 500.0));
}

#[test]
fn a_landing_short_of_the_old_floor_in_length_and_height_is_joined() {
    // The tower's landing: the new floor ends 17 units short of the open edge
    // and the edge lies 8 units higher.
    let meshes = platform_beside_a_raised_open_edge(617.0, 500.0, 8.0);
    let at =
        |vertex: [f64; 3], y: f64| (vertex[0] - 617.0).abs() < 1.0 && (vertex[1] - y).abs() < 1.0;
    let joined = meshes.iter().any(|mesh| {
        mesh.triangles.iter().any(|triangle| {
            let corners = triangle.map(|corner| mesh.vertices[corner]);
            corners.iter().any(|a| at(*a, 100.0)) && corners.iter().any(|b| at(*b, 500.0))
        })
    });
    assert!(joined, "{meshes:#?}");
}

/// The triangles of `mesh` reached from the triangle `start` over shared edges.
fn triangles_of_one_part(mesh: &RegionMesh, start: usize) -> std::collections::BTreeSet<usize> {
    let mut seen = std::collections::BTreeSet::from([start]);
    let mut queue = vec![start];
    while let Some(number) = queue.pop() {
        for side in mesh.sides.get(number).into_iter().flatten() {
            if let Side::Triangle(other) = side
                && seen.insert(*other)
            {
                queue.push(*other);
            }
        }
    }
    seen
}

/// Whether the ground at `a` and at `b` (each at about its height) lies on
/// triangles that are one part: one can walk from one over the shared edges
/// of the triangles to the other.
fn one_part(meshes: &[RegionMesh], a: ([f64; 2], f64), b: ([f64; 2], f64)) -> bool {
    let (Some(first), Some(second)) = (mesh_at(meshes, a.0, a.1), mesh_at(meshes, b.0, b.1)) else {
        return false;
    };
    if first != second {
        return false;
    }
    let mesh = &meshes[first];
    let on = |at: [f64; 2], z: f64| {
        mesh.triangles.iter().position(|triangle| {
            let corners = triangle.map(|corner| mesh.vertices[corner]);
            contains(corners, at) && (height_at(corners, at) - z).abs() < 30.0
        })
    };
    match (on(a.0, a.1), on(b.0, b.1)) {
        (Some(start), Some(end)) => triangles_of_one_part(mesh, start).contains(&end),
        _ => false,
    }
}

/// Two decks of ground, the west one at height 0 and the east one at `rise`,
/// with `gap` units between them where `between` stands (nothing for a crack).
fn two_decks(gap: f64, rise: f64, between: Vec<Tri>) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [512.0, 1024.0], 0.0);
    solids.extend(floor([512.0 + gap, 0.0], [1024.0 + gap, 1024.0], rise));
    solids.extend(between);
    solids
}

fn decks_joined(gap: f64, rise: f64, between: Vec<Tri>) -> bool {
    let solids = two_decks(gap, rise, between);
    let meshes = run(&solids, [0.0, 0.0], [1024.0 + gap, 1024.0], None);
    one_part(&meshes, ([250.0, 512.0], 0.0), ([780.0 + gap, 512.0], rise))
}

/// A face rising from `0` to `top` over the gap that starts at x 512: too
/// steep to walk, as the riser of a stair is.
fn riser(gap: f64, top: f64) -> Vec<Tri> {
    let (a, b, c, d) = (
        [512.0, 0.0, 0.0],
        [512.0 + gap, 0.0, top],
        [512.0 + gap, 1024.0, top],
        [512.0, 1024.0, 0.0],
    );
    vec![Tri { corners: [a, b, c] }, Tri { corners: [a, c, d] }]
}

#[test]
fn a_steep_face_a_column_wide_between_two_decks_a_step_apart_is_bridged() {
    // 20 up over 16: a face steeper than any character walks.
    assert!(decks_joined(16.0, 20.0, riser(16.0, 20.0)));
}

#[test]
fn a_crack_of_two_columns_between_decks_at_one_height_is_bridged() {
    assert!(decks_joined(32.0, 0.0, Vec::new()));
}

#[test]
fn a_gap_of_four_columns_is_not_bridged() {
    assert!(!decks_joined(64.0, 0.0, Vec::new()));
}

#[test]
fn decks_more_than_a_step_apart_are_not_bridged() {
    assert!(!decks_joined(16.0, 60.0, riser(16.0, 60.0)));
}

#[test]
fn a_wall_between_two_decks_is_not_bridged() {
    // Two columns thick and 200 high: nobody steps over.
    let wall = block([512.0, 0.0, 0.0], [544.0, 1024.0, 200.0]);
    assert!(!decks_joined(32.0, 0.0, wall));
}

#[test]
fn a_low_thing_in_open_ground_is_walked_round_not_bridged() {
    // One ground, a post of 16 on it: the heightfield keeps the post's top
    // as a floor of its own or not, and the ground round it is one part either
    // way; nothing is made over the post's sides.
    let mut solids = floor([0.0, 0.0], [1024.0, 1024.0], 0.0);
    solids.extend(block([480.0, 480.0, 0.0], [544.0, 544.0, 16.0]));
    let settings = Settings::skyrim(16.0);
    let mut field = raster::Heightfield::new(
        &settings,
        [0.0, 0.0],
        [1024.0, 1024.0],
        -4.0,
        400.0,
        1_000_000,
    )
    .unwrap();
    for tri in &solids {
        field.add(&settings, tri);
    }
    field.step_over_low_obstacles(11);
    let made = field.bridge_gaps(32, 11);
    assert_eq!(made, bridge::Bridged::default());
}

#[test]
fn what_is_bridged_stays_off_the_paths_laid_beside_paths_that_exist() {
    // Beside open edges of paths that exist the ground is left as it is: the
    // two decks stay apart there.
    let solids = two_decks(32.0, 0.0, Vec::new());
    let covered = |point: [f64; 3]| point[0] > 5000.0;
    let meshes = generate(
        &Settings::skyrim(16.0),
        &Input {
            solids: &solids,
            min: [0.0, 0.0],
            max: [1056.0, 1024.0],
            cell_side: None,
            seeds: &[],
            rooted: false,
            seams: Some(&Seams {
                covered: &covered,
                points: &[],
                segments: &[],
            }),
        },
    )
    .map_or_else(Vec::new, |made| made.meshes);
    assert!(!one_part(
        &meshes,
        ([250.0, 512.0], 0.0),
        ([812.0, 512.0], 0.0)
    ));
}

/// Two rooms joined by a stair corridor between walls: the west room at
/// height 0, the east one on a block `rise` high, the steps `width` wide.
fn rooms_up_a_narrow_stair(rise: f64, step: f64, width: f64) -> Vec<Tri> {
    let mut solids = floor([0.0, 0.0], [512.0, 1024.0], 0.0);
    solids.extend(block([1536.0, 0.0, 0.0], [2048.0, 1024.0, rise]));
    solids.extend(stairs(
        512.0,
        464.0,
        width,
        0.0,
        rise,
        step,
        1024.0 / (rise / step),
    ));
    // Walls along both sides of the stair.
    solids.extend(block([512.0, 400.0, 0.0], [1536.0, 464.0, rise + 200.0]));
    solids.extend(block(
        [512.0, 464.0 + width, 0.0],
        [1536.0, 464.0 + width + 64.0, rise + 200.0],
    ));
    solids
}

#[test]
fn a_narrow_stair_whose_steps_make_steep_slivers_is_not_left_with_a_hole() {
    let solids = rooms_up_a_narrow_stair(240.0, 40.0, 96.0);
    let meshes = run(&solids, [0.0, 0.0], [2048.0, 1024.0], None);
    assert!(
        one_part(&meshes, ([250.0, 512.0], 0.0), ([1800.0, 512.0], 240.0)),
        "{} regions",
        meshes.len()
    );
}

#[test]
fn the_timings_name_every_stage_and_the_rest() {
    let timings = Timings {
        collision: 1_000,
        voxels: 4_000,
        filter: 500,
        regions: 3_000,
        contours: 100,
        mesh: 900,
        checks: 200,
        links: 50,
        joints: 50,
        total: 10_000,
    };
    let stages = timings.stages();
    assert_eq!(stages[0], ("collision", 1_000));
    assert_eq!(stages[9], ("rest", 200));
    assert_eq!(stages[10], ("total", 10_000));
    // The shares are of the whole.
    assert!(timings.report().contains("voxels 4 ms (40.0 %)"));
    // Nothing is counted twice, and nothing divides by zero.
    assert_eq!(timings.plus(timings).total, 20_000);
    assert!(Timings::default().report().starts_with("total 0 ms:"));
    let more = Timings {
        total: 1,
        ..Timings::default()
    };
    assert_eq!(more.stages()[9], ("rest", 1));
}

#[test]
fn a_generated_place_carries_its_timings() {
    let solids = floor([0.0, 0.0], [512.0, 512.0], 0.0);
    let generated = generate(
        &Settings::skyrim(8.0),
        &Input {
            solids: &solids,
            min: [0.0, 0.0],
            max: [512.0, 512.0],
            cell_side: None,
            seeds: &[],
            rooted: false,
            seams: None,
        },
    )
    .expect("a floor can be generated");
    // The stages the generator times are all set between its start and end.
    assert_eq!(generated.meshes.len().min(1), 1);
    assert_eq!(generated.timings.collision, 0);
    assert_eq!(generated.timings.links, 0);
    assert_eq!(generated.timings.total, 0);
}

#[test]
fn the_median_of_the_timings_is_taken_stage_by_stage() {
    let run = |regions: u64, total: u64| Timings {
        regions,
        total,
        ..Timings::default()
    };
    // One run is its own median, and so is the middle one of three.
    assert_eq!(Timings::median(&[run(7, 70)]), run(7, 70));
    let three = [run(30, 100), run(10, 300), run(20, 200)];
    assert_eq!(Timings::median(&three), run(20, 200));
    // Of an even number the mean of the middle two; a stage on its own.
    let four = [run(10, 5), run(40, 5), run(20, 5), run(30, 9)];
    assert_eq!(Timings::median(&four), run(25, 5));
    assert_eq!(Timings::median(&[]), Timings::default());
}
