#![allow(clippy::assert_is_empty)]

use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::objects::{Bounds, Place, PlacedObject};
use mallet_core::reach::DestinationKind;
use proptest::prelude::*;

use mallet_core::facts::navmeshes::Beyond;

use super::*;
use crate::paths_graft::graft;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

fn world() -> RecordId {
    id("skyrim.esm", 0x3C)
}

fn place() -> Place {
    Place::Exterior {
        worldspace: world(),
    }
}

/// A mesh of `squares` squares of 100 units along x from `start` at height
/// `z`, two triangles each, the triangles leading onto each other in a
/// chain, in the version of `plugin`.
fn strip(plugin: &str, start: i32, squares: i32, z: i32) -> NavmeshShape {
    let mut shape = NavmeshShape {
        id: id("skyrim.esm", 0x10),
        plugin: plugin.to_owned(),
        used: false,
        place: place(),
        place_name: Some("Tamriel 0,0".to_owned()),
        vertices: Vec::new(),
        triangles: Vec::new(),
        edges: Vec::new(),
        doors: Vec::new(),
    };
    add(&mut shape, start, squares, z);
    shape
}

/// Squares appended to `shape`, sharing the corners of its last square
/// where they start at its east end; the triangles are joined by their
/// corners.
fn add(shape: &mut NavmeshShape, start: i32, squares: i32, z: i32) {
    let shares = shape.vertices.len() >= 2
        && shape
            .vertices
            .iter()
            .rev()
            .take(2)
            .all(|corner| corner[0] == start);
    let mut first = u32::try_from(shape.vertices.len()).unwrap_or_default();
    if shares {
        first -= 2;
    } else {
        shape.vertices.push([start, 100, z]);
        shape.vertices.push([start, 200, z]);
    }
    for i in 1..=squares {
        shape.vertices.push([start + i * 100, 100, z]);
        shape.vertices.push([start + i * 100, 200, z]);
    }
    for i in 0..squares {
        let a = first + u32::try_from(i * 2).unwrap_or_default();
        shape.triangles.push([a, a + 2, a + 3]);
        shape.triangles.push([a, a + 3, a + 1]);
    }
    join(shape);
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
                *slot = Beyond::Triangle(u32::try_from(other).unwrap_or_default());
            }
        }
        edges.push(out);
    }
    shape.edges = edges;
}

fn furniture(plugin: &str, local_id: u32, position: [i32; 3]) -> PlacedDestination {
    PlacedDestination {
        id: id(plugin, local_id),
        plugin: plugin.to_owned(),
        kind: DestinationKind::Furniture,
        name: Some(format!("bench {local_id:x}")),
        spoken: false,
        place: place(),
        position,
        leads_to: None,
    }
}

fn builds_on(plugin: &str, master: &str) -> bool {
    plugin != master && master.eq_ignore_ascii_case("skyrim.esm")
}

fn official(plugin: &str) -> bool {
    plugin.eq_ignore_ascii_case("skyrim.esm")
}

fn location() -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 0,
        y: 0,
    }
}

/// The provenance of `versions` (the last wins) with `destinations`.
fn provenance_of(
    versions: &[NavmeshShape],
    destinations: &[PlacedDestination],
    winner_objects: &[Point],
) -> Option<PathProvenance> {
    let list: Vec<&NavmeshShape> = versions.iter().collect();
    let plugins = Plugins {
        builds_on: &builds_on,
        official: &official,
    };
    provenance(&MeshInput {
        versions: &list,
        neighbours: &[],
        destinations,
        location: &location(),
        winner_objects,
        plugins: &plugins,
        connected: &|_| false,
    })
}

/// The game's four squares, the stable mod's yard east of them with a bench
/// only its paths reach, and the later mod's version.
fn game() -> NavmeshShape {
    strip("Skyrim.esm", 0, 4, 0)
}

fn stables() -> NavmeshShape {
    let mut shape = game();
    shape.plugin = "Stables.esp".to_owned();
    add(&mut shape, 400, 6, 0);
    shape
}

fn yard_bench() -> PlacedDestination {
    furniture("Stables.esp", 0x800, [900, 150, 0])
}

#[test]
fn an_override_that_serves_nothing_of_its_own_is_preventive() {
    // Bench Patch saved the game's mesh again: the bench of the stables is
    // served only by the stables' version.
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    let versions = [game(), stables(), clockwork];
    let found = provenance_of(&versions, &[yard_bench()], &[]).unwrap();
    assert_eq!(found.winner, "Bench Patch.esp");
    assert_eq!(found.base.as_deref(), Some("Skyrim.esm"));
    assert_eq!(found.class, Some(OverrideClass::Preventive));
    assert!(found.change.few);
    assert!(found.winner_serves.is_empty());
    assert_eq!(found.losers.len(), 1);
    assert_eq!(found.losers[0].plugin, "Stables.esp");
    // Who placed it and whose paths serve it.
    let [bench] = found.losers[0].serves.as_slice() else {
        panic!("{:?}", found.losers);
    };
    assert_eq!(bench.placed_by, "stables.esp");
    assert_eq!(bench.moved_by, "stables.esp");
}

#[test]
fn an_override_that_serves_its_own_places_has_own_paths() {
    // Bench Patch lays a yard west of the game's squares and places a bench
    // on it; the stables laid nothing anybody walks to.
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    add(&mut clockwork, -700, 7, 0);
    let mut quiet = game();
    quiet.plugin = "Stables.esp".to_owned();
    quiet.vertices.push([50, 300, 0]);
    quiet.triangles.push([1, 3, 10]);
    join(&mut quiet);
    let own = furniture("Bench Patch.esp", 0x800, [-600, 150, 0]);
    let versions = [game(), quiet, clockwork];
    let found = provenance_of(&versions, &[own], &[]).unwrap();
    assert_eq!(found.class, Some(OverrideClass::OwnPaths));
    assert_eq!(found.winner_serves.len(), 1);
    assert!(found.losers[0].serves.is_empty());
}

#[test]
fn both_sides_serving_something_is_mixed() {
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    add(&mut clockwork, -700, 7, 0);
    let versions = [game(), stables(), clockwork];
    let own = furniture("Bench Patch.esp", 0x801, [-600, 150, 0]);
    let found = provenance_of(&versions, &[yard_bench(), own], &[]).unwrap();
    assert_eq!(found.class, Some(OverrideClass::Mixed));
    assert_eq!(found.winner_serves.len(), 1);
    assert_eq!(found.losers[0].serves.len(), 1);
}

#[test]
fn a_thing_the_override_placed_near_its_changes_is_its_own() {
    // A few moved vertices change little, but a crate its plugin placed
    // beside them makes it its own work.
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    clockwork.vertices[3] = [100, 200, 4];
    let versions = [game(), stables(), clockwork];
    let bench = [yard_bench()];
    let without = provenance_of(&versions, &bench, &[]).unwrap();
    assert_eq!(without.class, Some(OverrideClass::Preventive));
    let with = provenance_of(&versions, &bench, &[[120.0, 150.0, 0.0]]).unwrap();
    assert_eq!(with.change.objects_near, 1);
    assert_eq!(with.class, Some(OverrideClass::Mixed));
    // Far away, it is no matter.
    let far = provenance_of(&versions, &bench, &[[5000.0, 150.0, 0.0]]).unwrap();
    assert_eq!(far.class, Some(OverrideClass::Preventive));
}

#[test]
fn a_door_or_many_changes_make_an_override_its_own() {
    let few = OverrideChange {
        few: true,
        ..OverrideChange::default()
    };
    assert_eq!(classify(&few, 0, 0), OverrideClass::Preventive);
    assert_eq!(classify(&few, 0, 3), OverrideClass::Preventive);
    assert_eq!(classify(&few, 1, 0), OverrideClass::OwnPaths);
    assert_eq!(classify(&few, 1, 2), OverrideClass::Mixed);
    let door = OverrideChange {
        doors: 1,
        ..few.clone()
    };
    assert_eq!(classify(&door, 0, 0), OverrideClass::OwnPaths);
    let many = OverrideChange::default();
    assert_eq!(classify(&many, 0, 0), OverrideClass::OwnPaths);
    assert_eq!(classify(&many, 0, 1), OverrideClass::Mixed);
}

#[test]
fn the_game_s_own_version_or_a_single_one_has_no_override() {
    assert!(provenance_of(&[game()], &[], &[]).is_none());
    // The winner is the game's own plugin.
    let versions = [stables(), game()];
    assert!(provenance_of(&versions, &[], &[]).is_none());
}

#[test]
fn placers_are_counted_most_first() {
    let list = [
        furniture("Stables.esp", 1, [0; 3]),
        furniture("Skyrim.esm", 2, [0; 3]),
        furniture("stables.esp", 3, [0; 3]),
    ];
    let counts = placers(&list);
    assert_eq!(counts[0].plugin, "stables.esp");
    assert_eq!(counts[0].count, 2);
    assert_eq!(counts[1].count, 1);
}

fn stacked_game() -> Vec<NavmeshShape> {
    // The game's squares, and a mod's own mesh laid over the east two of
    // them and beyond.
    let mut vanilla = strip("Skyrim.esm", 0, 4, 0);
    vanilla.used = true;
    let mut mine = strip("Stables.esp", 400, 10, 0);
    mine.id = id("stables.esp", 0x800);
    mine.used = true;
    // Each lies in the net of the world: one edge leads on to a mesh that
    // is not read.
    let out = Beyond::Link {
        navmesh: id("skyrim.esm", 0x999),
        triangle: 0,
    };
    vanilla.edges[0][2] = out.clone();
    mine.edges[0][2] = out;
    vec![vanilla, mine]
}

#[test]
fn what_each_of_two_stacked_meshes_serves_alone_is_told() {
    let used = stacked_game();
    let bench_in_game = furniture("Skyrim.esm", 0x20, [-100, 150, 0]);
    let bench_in_both = furniture("Skyrim.esm", 0x21, [420, 150, 0]);
    let bench_in_mine = furniture("Stables.esp", 0x800, [900, 150, 0]);
    let triangles = [[[200, 100, 0], [300, 100, 0], [300, 200, 0]]];
    let found = stack_provenance(
        &used,
        &[bench_in_game, bench_in_both, bench_in_mine],
        "stables.esp",
        "skyrim.esm",
        true,
        &triangles,
    );
    // Without the mod's mesh the west end and the middle remain; without
    // the game's, only the mod's. The two meshes are one net where they
    // touch, so what only one reaches is what lies on its own part.
    assert_eq!(found.first_serves.len(), 1, "{found:?}");
    assert_eq!(found.first_serves[0].placed_by, "stables.esp");
    assert!(found.game);
    assert!(found.redundant + u32::try_from(found.second_serves.len()).unwrap_or(0) >= 1);
}

fn rock(position: [i32; 3], min: [i32; 3], max: [i32; 3]) -> (PlacedObject, Bounds) {
    (
        PlacedObject {
            id: id("rocks.esp", 0x800),
            plugin: "Rocks.esp".to_owned(),
            base: id("rocks.esp", 0x801),
            place: place(),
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

/// The graft of the stables' yard into the clockwork's copy of the game's
/// squares.
fn grafted() -> (Graft, NavmeshShape) {
    let base = game();
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    let graft = graft(&clockwork, &stables(), &[&base], &[], &[], &[], &[]).unwrap();
    (graft, clockwork)
}

#[test]
fn restored_triangles_that_run_through_an_object_are_named() {
    let (graft, clockwork) = grafted();
    assert!(graft.counts.grafted > 0);
    let none = obstacle_violations(&graft, clockwork.triangles.len(), &[], &[], &[]);
    assert!(none.is_empty());
    // A boulder another mod placed in the yard after the stables were made.
    let (object, bounds) = rock([550, 150, 0], [-80, -80, 0], [80, 80, 160]);
    let hidden = [Hidden {
        object: &object,
        mesh: None::<&ModelMesh>,
        bounds: Some(&bounds),
        kind: None,
    }];
    let found = obstacle_violations(&graft, clockwork.triangles.len(), &hidden, &[], &[]);
    assert!(!found.is_empty());
    assert!(found.iter().all(|each| each.obstacle == Obstacle::Object));
    assert!(found.iter().all(|each| each.from_loser.is_some()));
    // The same boulder, but one the stables were made with, stands.
    let made_with = [Hidden {
        object: &object,
        mesh: None::<&ModelMesh>,
        bounds: Some(&bounds),
        kind: None,
    }];
    let found = obstacle_violations(&graft, clockwork.triangles.len(), &[], &made_with, &[]);
    assert!(found.is_empty());
}

#[test]
fn restored_triangles_over_a_hole_the_override_kept_are_named() {
    let (graft, clockwork) = grafted();
    // The override took a triangle out of the version it was made from, in
    // the middle of the yard.
    let hole = [[
        [520.0, 120.0, 0.0],
        [580.0, 120.0, 0.0],
        [550.0, 180.0, 0.0],
    ]];
    let found = obstacle_violations(&graft, clockwork.triangles.len(), &[], &[], &hole);
    assert!(!found.is_empty());
    assert!(found.iter().all(|each| each.obstacle == Obstacle::Hole));
    // A hole far away touches nothing.
    let far = [[
        [3000.0, 120.0, 0.0],
        [3060.0, 120.0, 0.0],
        [3030.0, 180.0, 0.0],
    ]];
    assert!(obstacle_violations(&graft, clockwork.triangles.len(), &[], &[], &far).is_empty());
}

#[test]
fn holes_are_what_the_winner_took_out_of_the_versions_it_was_made_from() {
    let base = game();
    let mut clockwork = game();
    clockwork.triangles.truncate(6);
    join(&mut clockwork);
    let holes = holes_of(&clockwork, &[&base]);
    assert_eq!(holes.len(), 2);
    assert!(holes_of(&base, &[&base]).is_empty());
}

#[test]
fn a_walkable_stone_carries_the_triangles_it_has_a_wall_beside() {
    let (graft, clockwork) = grafted();
    // A model with a flat top at the height of the yard and a tall wall
    // beside it: the wall alone would block, the top carries the paths.
    let mesh = ModelMesh {
        points: vec![
            [-100, -100, 0],
            [100, -100, 0],
            [100, 100, 0],
            [-100, 100, 0],
            [50, -100, 200],
            [50, 100, 200],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 0]],
        collision: None,
    };
    let (object, _) = rock([550, 150, 0], [0; 3], [1; 3]);
    let hidden = [Hidden {
        object: &object,
        mesh: Some(&mesh),
        bounds: None,
        kind: None,
    }];
    let found = obstacle_violations(&graft, clockwork.triangles.len(), &hidden, &[], &[]);
    // The wall alone stands in the way of some of them.
    let wall = ModelMesh {
        triangles: vec![[4, 5, 0]],
        ..mesh.clone()
    };
    let wall_only = [Hidden {
        object: &object,
        mesh: Some(&wall),
        bounds: None,
        kind: None,
    }];
    let named = obstacle_violations(&graft, clockwork.triangles.len(), &wall_only, &[], &[]);
    assert!(!named.is_empty(), "the wall must block something");
    // The triangles on its top are carried by it; none is named for it.
    let on_top = found
        .iter()
        .filter(|each| {
            let corners = mesh_corners(&graft.after, graft.after.triangles[each.number as usize]);
            corners.is_some_and(|corners| {
                let middle = triangle_middle(&corners);
                middle[0] > 450.0 && middle[0] < 650.0
            })
        })
        .count();
    assert_eq!(on_top, 0, "{found:?}");
}

proptest! {
    #[test]
    fn provenance_never_panics(
        squares in 0i32..5,
        z in -500i32..500,
        px in -2000i32..2000,
        count in 1usize..4,
        door in 0u32..30,
    ) {
        let mut versions = vec![game()];
        for index in 0..count {
            let mut shape = strip(&format!("Mod{index}.esp"), 0, squares, z);
            shape.doors.push((door, id("mod.esp", 5)));
            // Damaged: a triangle naming a corner that is not there.
            shape.triangles.push([0, 1, 4000]);
            shape.edges.push([Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]);
            versions.push(shape);
        }
        let bench = furniture("Mod0.esp", 3, [px, 150, 0]);
        let found = provenance_of(&versions, std::slice::from_ref(&bench), &[[f64::from(px), 0.0, 0.0]]);
        prop_assert!(found.is_some());
        let used: Vec<NavmeshShape> = versions.iter().cloned().map(|mut shape| { shape.used = true; shape }).collect();
        let triangles = [[[px, 100, 0], [px + 10, 100, 0], [px, 110, 0]]];
        let _ = stack_provenance(&used, &[bench], "mod0.esp", "skyrim.esm", false, &triangles);
        let _ = placers(&[]);
    }
}

#[test]
fn the_triangles_a_violation_names_are_left_out_of_the_graft_made_again() {
    use crate::paths_graft::graft_excluding;
    use std::collections::BTreeSet;
    let base = game();
    let mut clockwork = game();
    clockwork.plugin = "Bench Patch.esp".to_owned();
    let loser = stables();
    let first = graft(&clockwork, &loser, &[&base], &[], &[], &[], &[]).unwrap();
    let named: BTreeSet<u32> = first
        .grafted
        .iter()
        .take(2)
        .map(|(from, _)| *from)
        .collect();
    assert_eq!(named.len(), 2);
    let again = graft_excluding(&clockwork, &loser, &[&base], &[], &[], &[], &[], &named);
    match again {
        Ok(again) => {
            assert_eq!(again.counts.blocked, 2);
            assert!(again.grafted.iter().all(|(from, _)| !named.contains(from)));
        }
        // What is left would join nothing.
        Err((reason, counts)) => {
            assert_eq!(counts.blocked, 2, "{reason:?}");
        }
    }
    // Plain `plan_with` takes the same list through `Checks`.
    let plugins = Plugins {
        builds_on: &builds_on,
        official: &official,
    };
    let versions = [&base, &loser, &clockwork];
    let excluded: Vec<u32> = named.iter().copied().collect();
    let planned = crate::paths_between::plan_with(
        &versions,
        &[],
        &|_| false,
        &plugins,
        crate::paths_between::Checks {
            graft: true,
            objects: &[],
            exclude: &excluded,
        },
    );
    if let crate::paths_between::Fix::Graft { graft, .. } = planned.fix {
        assert!(graft.counts.blocked >= 2);
    }
}
