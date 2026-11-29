#![allow(clippy::many_single_char_names)]

use std::collections::BTreeSet;

use mallet_core::facts::RecordId;
use mallet_core::facts::navmeshes::GroundCell;
use mallet_core::facts::objects::{Bounds, PlacedObject};
use proptest::prelude::*;

use super::*;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId {
        plugin: plugin.to_lowercase(),
        local_id,
    }
}

fn world() -> RecordId {
    id("Skyrim.esm", 0x3C)
}

fn outside() -> Place {
    Place::Exterior {
        worldspace: world(),
    }
}

/// A square of ground from 0 to `side` at height 0, in squares of `step`,
/// two triangles each, joined where they share an edge.
fn ground_mesh(side: i32, step: i32) -> NavmeshShape {
    let count = side / step;
    let mut vertices = Vec::new();
    for row in 0..=count {
        for column in 0..=count {
            vertices.push([column * step, row * step, 0]);
        }
    }
    let at = |column: i32, row: i32| u32::try_from(row * (count + 1) + column).unwrap();
    let mut triangles = Vec::new();
    for row in 0..count {
        for column in 0..count {
            let (a, b, c, d) = (
                at(column, row),
                at(column + 1, row),
                at(column + 1, row + 1),
                at(column, row + 1),
            );
            triangles.push([a, b, c]);
            triangles.push([a, c, d]);
        }
    }
    mesh(vertices, triangles)
}

/// A mesh with the given vertices and triangles; the edges are found where
/// two triangles share one.
fn mesh(vertices: Vec<[i32; 3]>, triangles: Vec<[u32; 3]>) -> NavmeshShape {
    let mut edges = vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()];
    for (index, triangle) in triangles.iter().enumerate() {
        for edge in 0..3 {
            let (a, b) = (triangle[edge], triangle[(edge + 1) % 3]);
            if let Some(other) = triangles
                .iter()
                .position(|other| (0..3).any(|k| other[k] == b && other[(k + 1) % 3] == a))
            {
                edges[index][edge] = Beyond::Triangle(u32::try_from(other).unwrap());
            }
        }
    }
    NavmeshShape {
        id: id("Skyrim.esm", 0x100),
        plugin: "Skyrim.esm".to_owned(),
        used: true,
        place: outside(),
        place_name: Some("Tamriel 0,0".to_owned()),
        vertices,
        triangles,
        edges,
        doors: Vec::new(),
    }
}

fn near(navmeshes: Vec<NavmeshShape>) -> NearHidden {
    NearHidden {
        navmeshes,
        ground: vec![GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![0; 33 * 33],
            water: None,
        }],
    }
}

/// An object of a mod at `position`, whose shape is the box `bounds`.
fn placed(local_id: u32, position: [i32; 3], rotation: [i32; 3]) -> PlacedObject {
    PlacedObject {
        id: id("Houses.esp", local_id),
        plugin: "Houses.esp".to_owned(),
        base: id("Houses.esp", local_id + 1),
        place: outside(),
        position,
        rotation,
        scale: 1000,
        persistent: false,
        large: false,
        moved: None,
    }
}

fn corners(shape: &NavmeshShape, number: u32) -> [[f64; 3]; 3] {
    shape.triangles[number as usize].map(|vertex| shape.vertices[vertex as usize].map(f64::from))
}

fn middle(corners: [[f64; 3]; 3]) -> [f64; 3] {
    [0, 1, 2].map(|axis| corners.iter().map(|corner| corner[axis]).sum::<f64>() / 3.0)
}

/// Every edge of a new triangle that leads onto a triangle of the same mesh
/// is answered by that triangle.
fn holds_together(shape: &NavmeshShape, added: &[u32]) {
    for number in added {
        for beyond in &shape.edges[*number as usize] {
            if let Beyond::Triangle(other) = beyond {
                assert!(
                    shape.edges[*other as usize].contains(&Beyond::Triangle(*number)),
                    "triangle {other} does not lead back to {number}"
                );
            }
        }
    }
}

#[test]
fn a_house_on_the_paths_is_cut_out_and_walked_around() {
    let near = near(vec![ground_mesh(1024, 256)]);
    let house = placed(0x800, [512, 512, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-100, -100, 0],
        max: [100, 100, 300],
    };
    let new = [Hidden {
        object: &house,
        mesh: None,
        bounds: Some(&bounds),
    }];
    let built = build(&near, &new, &[]);
    assert!(!built.too_large);
    assert_eq!(built.repair.navmeshes.len(), 1);
    let mesh = &built.repair.navmeshes[0];
    // The squares around 512,512 the house stands in are taken out.
    assert_ne!(mesh.removed, BTreeSet::new());
    for number in &mesh.removed {
        let [x, y, _] = middle(corners(&near.navmeshes[0], *number));
        assert!((x - 512.0).abs() < 384.0 && (y - 512.0).abs() < 384.0);
    }
    // New paths are laid around it, never inside it, and join the rest.
    assert_ne!(mesh.added, Vec::<u32>::new());
    for number in &mesh.added {
        let corners = corners(&mesh.after, *number);
        let [x, y, z] = middle(corners);
        assert!(
            (x - 512.0).abs() > 100.0 || (y - 512.0).abs() > 100.0,
            "a new triangle lies in the house at {x},{y}"
        );
        assert!(z.abs() < 1.0);
        let [a, b, c] = corners;
        assert!(crate::tin::orient(a, b, c) > 0.0);
    }
    assert!(built.repair.laid.iter().all(|laid| laid.joined > 0));
    holds_together(&mesh.after, &mesh.added);
    // Some old triangle leads onto a new one.
    let joined = mesh.after.edges.iter().enumerate().any(|(index, edges)| {
        !mesh.added.contains(&u32::try_from(index).unwrap())
            && edges.iter().any(
                |beyond| matches!(beyond, Beyond::Triangle(other) if mesh.added.contains(other)),
            )
    });
    assert!(joined);
}

#[test]
fn a_platform_without_paths_gets_paths_on_top() {
    let near = near(vec![ground_mesh(1024, 128)]);
    // 256 units square, 32 high, beside the paths' east edge.
    let platform = placed(0x810, [1200, 512, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-128, -128, 0],
        max: [128, 128, 32],
    };
    let new = [Hidden {
        object: &platform,
        mesh: None,
        bounds: Some(&bounds),
    }];
    let built = build(&near, &new, &[]);
    let mesh = &built.repair.navmeshes[0];
    // Nothing of the paths is taken out: it stands beside them.
    assert_eq!(mesh.removed, BTreeSet::new());
    let tops = mesh
        .added
        .iter()
        .filter(|number| {
            let [x, _, z] = middle(corners(&mesh.after, **number));
            x > 1100.0 && (z - 32.0).abs() < 1.0
        })
        .count();
    assert!(tops > 0, "nothing laid on the platform");
    holds_together(&mesh.after, &mesh.added);
}

#[test]
fn a_wall_across_the_paths_is_not_walked_through() {
    let near = near(vec![ground_mesh(1024, 256)]);
    // 400 long from west to east, 16 thick, 200 high, across the middle of
    // a row of the game's triangles, as walls mostly stand.
    let wall = placed(0x820, [512, 640, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-200, -8, 0],
        max: [200, 8, 200],
    };
    let new = [Hidden {
        object: &wall,
        mesh: None,
        bounds: Some(&bounds),
    }];
    let built = build(&near, &new, &[]);
    let mesh = &built.repair.navmeshes[0];
    assert_ne!(mesh.removed, BTreeSet::new());
    // Both sides of the wall are laid again.
    let sides = |north: bool| {
        mesh.added.iter().any(|number| {
            let [_, y, _] = middle(corners(&mesh.after, *number));
            if north { y > 648.0 } else { y < 632.0 }
        })
    };
    assert!(sides(true) && sides(false));
    for number in &mesh.added {
        let [a, b, c] = corners(&mesh.after, *number);
        let (low, high) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        let west = a[0].min(b[0]).min(c[0]);
        let east = a[0].max(b[0]).max(c[0]);
        let across = low < 632.0 && high > 648.0 && east > 312.0 && west < 712.0;
        assert!(!across, "triangle {number} runs through the wall");
    }
    holds_together(&mesh.after, &mesh.added);
}

#[test]
fn objects_beside_the_paths_without_ground_to_walk_change_nothing() {
    let near = near(vec![ground_mesh(1024, 128)]);
    // A tall pillar far beside the paths, narrower than a column.
    let pillar = placed(0x830, [3000, 3000, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-8, -8, 0],
        max: [8, 8, 400],
    };
    let new = [Hidden {
        object: &pillar,
        mesh: None,
        bounds: Some(&bounds),
    }];
    let built = build(&near, &new, &[]);
    assert_eq!(built.repair.navmeshes, Vec::new());
    assert_eq!(built.repair.laid, Vec::new());
}

#[test]
fn nothing_to_build_without_objects() {
    let near = near(vec![ground_mesh(512, 128)]);
    assert_eq!(build(&near, &[], &[]), Built::default());
}

#[test]
fn a_place_too_large_is_left_alone() {
    let near = near(vec![ground_mesh(512, 128)]);
    let huge = placed(0x840, [0, 0, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-20_000, -20_000, 0],
        max: [20_000, 20_000, 100],
    };
    let new = [Hidden {
        object: &huge,
        mesh: None,
        bounds: Some(&bounds),
    }];
    let built = build(&near, &new, &[]);
    assert!(built.too_large);
    assert_eq!(built.repair.navmeshes, Vec::new());
}

#[test]
fn the_space_under_a_low_box_is_no_place_to_stand() {
    let land = |_: f64, _: f64| Some(0.0);
    let object = placed(0x850, [0, 0, 0], [0, 0, 0]);
    let bounds = Bounds {
        min: [-64, -64, 0],
        max: [64, 64, 30],
    };
    let surface = Surface::of(&Hidden {
        object: &object,
        mesh: None,
        bounds: Some(&bounds),
    })
    .unwrap();
    let heights = standing(0.0, 0.0, &[], &[&surface], &land);
    assert_eq!(heights, vec![30.0]);
    // Beside it, the land.
    let beside = standing(200.0, 0.0, &[], &[&surface], &land);
    assert_eq!(beside, vec![0.0]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever objects stand wherever, building never panics, and every new
    /// triangle names corners the mesh has.
    #[test]
    fn building_never_panics(
        objects in prop::collection::vec(
            (
                -600i32..1600,
                -600i32..1600,
                -200i32..200,
                0i32..6283,
                (1i32..400, 1i32..400, -50i32..400),
            ),
            0..4,
        ),
        side in 1i32..6,
    ) {
        let near = near(vec![ground_mesh(side * 128, 128)]);
        let placed: Vec<(PlacedObject, Bounds)> = objects
            .iter()
            .enumerate()
            .map(|(index, (x, y, z, turn, (wide, deep, high)))| {
                (
                    placed(u32::try_from(index).unwrap() * 2 + 0x900, [*x, *y, *z], [0, 0, *turn]),
                    Bounds { min: [-wide, -deep, (*high).min(0)], max: [*wide, *deep, (*high).max(1)] },
                )
            })
            .collect();
        let new: Vec<Hidden<'_>> = placed
            .iter()
            .map(|(object, bounds)| Hidden { object, mesh: None, bounds: Some(bounds) })
            .collect();
        let built = build(&near, &new, &[]);
        for mesh in &built.repair.navmeshes {
            let vertices = mesh.after.vertices.len();
            for number in &mesh.added {
                let triangle = mesh.after.triangles.get(*number as usize).unwrap();
                prop_assert!(triangle.iter().all(|vertex| (*vertex as usize) < vertices));
            }
            prop_assert_eq!(mesh.after.triangles.len(), mesh.after.edges.len());
        }
    }
}
