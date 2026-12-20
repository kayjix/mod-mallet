use mallet_core::facts::PluginFacts;
use mallet_core::facts::navmeshes::{
    AddedNavmesh, NavmeshChange, NavmeshChanges, NavmeshFacts, NearHidden,
};
use mallet_core::facts::objects::Place;
use mallet_core::{ArgValue, NoModSource};
use proptest::prelude::*;

use super::*;
use crate::run_all;

const INN: &str = "Inn";

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

/// A version of the mesh `mesh` by `plugin`: a square of `size` units
/// whose south-west corner is at `x`, `y`, at height `z`, as two
/// triangles joined to each other.
fn square(mesh: RecordId, plugin: &str, [x, y, z]: [i32; 3], size: i32) -> NavmeshShape {
    NavmeshShape {
        id: mesh,
        plugin: plugin.to_owned(),
        used: true,
        place: Place::Interior {
            cell: id("skyrim.esm", 0x20),
        },
        place_name: Some(INN.to_owned()),
        vertices: vec![
            [x, y, z],
            [x + size, y, z],
            [x + size, y + size, z],
            [x, y + size, z],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: vec![
            [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(1)],
            [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
        ],
        doors: Vec::new(),
    }
}

/// The paths read: `shapes` in load order, the last version of each mesh
/// used.
fn read(mut shapes: Vec<NavmeshShape>) -> BetweenMods {
    for index in 0..shapes.len() {
        let later = shapes
            .iter()
            .skip(index + 1)
            .any(|other| other.id == shapes[index].id);
        shapes[index].used = !later;
    }
    BetweenMods {
        near: NearHidden {
            navmeshes: shapes,
            ground: Vec::new(),
        },
        destinations: Vec::new(),
        official: vec!["Skyrim.esm".to_owned()],
    }
}

fn inn() -> PathLocation {
    PathLocation::Interior {
        cell: INN.to_owned(),
    }
}

/// The game's floor of the inn: 1,000 units square.
fn game_floor() -> NavmeshShape {
    square(id("skyrim.esm", 0x10), "Skyrim.esm", [0, 0, 0], 1000)
}

#[test]
fn a_mods_own_mesh_on_the_games_floor_is_stacked() {
    let read = read(vec![
        game_floor(),
        square(id("tavern.esp", 0x800), "Tavern.esp", [200, 200, 30], 400),
    ]);

    let stacks = stacks_at(&read, &inn());

    assert_eq!(stacks.len(), 1);
    let stack = &stacks[0];
    assert_eq!(stack.place, INN);
    assert_eq!(
        (stack.first.as_str(), stack.second.as_str()),
        ("Tavern.esp", "Skyrim.esm")
    );
    assert!(stack.game);
    // 400 by 400 units, 160,000 square units, are about 33 square metres.
    assert_eq!(stack.square_metres, 33);
    assert_eq!(
        stack.navmeshes,
        vec![
            "skyrim.esm:000010".to_owned(),
            "tavern.esp:000800".to_owned()
        ]
    );
    assert_eq!(stack.first_triangles.len(), 2);
    assert_eq!(stack.second_triangles.len(), 2);
}

#[test]
fn a_floor_of_two_very_wide_triangles_is_still_found_under_a_mods_mesh() {
    // 30,000 units across: each triangle spans more squares than one is
    // sorted into, so it is compared with every triangle instead.
    let wide = square(id("skyrim.esm", 0x10), "Skyrim.esm", [0, 0, 0], 30_000);
    let small = square(
        id("tavern.esp", 0x800),
        "Tavern.esp",
        [20_000, 5_000, 30],
        400,
    );
    for shapes in [
        vec![wide.clone(), small.clone()],
        // The wide one asking, the small ones sorted.
        vec![small, wide],
    ] {
        let found = stacks_at(&read(shapes), &inn());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].first, "Tavern.esp");
        assert_eq!(found[0].second_triangles.len(), 1);
    }
}

#[test]
fn a_deck_over_the_floor_is_another_floor() {
    let read = read(vec![
        game_floor(),
        square(id("tavern.esp", 0x800), "Tavern.esp", [200, 200, 200], 400),
    ]);
    assert_eq!(stacks_at(&read, &inn()), Vec::<PathStack>::new());
}

#[test]
fn a_mesh_beside_another_only_touches_it() {
    let read = read(vec![
        game_floor(),
        square(id("tavern.esp", 0x800), "Tavern.esp", [1000, 0, 0], 400),
    ]);
    assert_eq!(stacks_at(&read, &inn()), Vec::<PathStack>::new());
}

#[test]
fn a_sliver_over_the_border_is_not_told() {
    // 60 by 100 units over the game's floor: 6,000 square units.
    let read = read(vec![
        game_floor(),
        square(id("tavern.esp", 0x800), "Tavern.esp", [940, 0, 0], 100),
    ]);
    assert_eq!(stacks_at(&read, &inn()), Vec::<PathStack>::new());
}

#[test]
fn triangles_linked_to_each_other_are_not_stacked() {
    let mut floor = game_floor();
    let mut tavern = square(id("tavern.esp", 0x800), "Tavern.esp", [0, 0, 0], 1000);
    // Every triangle of each links to the one it lies on: the author made
    // them together.
    for (index, edges) in tavern.edges.iter_mut().enumerate() {
        edges[1] = Beyond::Link {
            navmesh: id("skyrim.esm", 0x10),
            triangle: u32::try_from(index).unwrap(),
        };
    }
    for (index, edges) in floor.edges.iter_mut().enumerate() {
        edges[1] = Beyond::Link {
            navmesh: id("tavern.esp", 0x800),
            triangle: u32::try_from(index).unwrap(),
        };
    }
    assert_eq!(
        stacks_at(&read(vec![floor, tavern]), &inn()),
        Vec::<PathStack>::new()
    );
}

#[test]
fn two_mods_are_named_in_the_same_order_whatever_loads_first() {
    let bards = || square(id("bards.esp", 0x800), "Bards.esp", [0, 0, 0], 500);
    let alley = || square(id("alley.esp", 0x900), "Alley.esp", [100, 100, 10], 500);

    let one = stacks_at(&read(vec![bards(), alley()]), &inn());
    let other = stacks_at(&read(vec![alley(), bards()]), &inn());

    assert_eq!(one.len(), 1);
    assert_eq!(one, other);
    assert_eq!(
        (one[0].first.as_str(), one[0].second.as_str(), one[0].game),
        ("Alley.esp", "Bards.esp", false)
    );
}

#[test]
fn a_mod_over_its_own_paths_is_its_own_business() {
    // Tavern.esp changes the game's mesh: it lays a floor of its own into
    // it, and a mesh of its own over that.
    let changed = square(id("skyrim.esm", 0x10), "Tavern.esp", [0, 0, 2], 1000);
    let read = read(vec![
        game_floor(),
        changed,
        square(id("tavern.esp", 0x800), "Tavern.esp", [200, 200, 0], 400),
    ]);
    assert_eq!(stacks_at(&read, &inn()), Vec::<PathStack>::new());
}

#[test]
fn a_later_mod_that_brings_back_the_games_floor_is_named() {
    // Tavern.esp cut the game's floor away under its own mesh; Rugs.esp,
    // made without it, carries the game's floor again, with its corners
    // moved a little, so the floor there is Rugs.esp's.
    let cut = square(id("skyrim.esm", 0x10), "Tavern.esp", [0, 0, 0], 100);
    let rugs = square(id("skyrim.esm", 0x10), "Rugs.esp", [0, 0, 1], 1000);
    let read = read(vec![
        game_floor(),
        cut,
        rugs,
        square(id("tavern.esp", 0x800), "Tavern.esp", [200, 200, 0], 400),
    ]);

    let stacks = stacks_at(&read, &inn());

    assert_eq!(stacks.len(), 1);
    assert_eq!(
        (stacks[0].first.as_str(), stacks[0].second.as_str()),
        ("Rugs.esp", "Tavern.esp")
    );
}

fn plugin(name: &str) -> PluginFacts {
    PluginFacts {
        name: name.to_owned(),
        path: GamePath::new("data").join(name),
        masters: vec!["Skyrim.esm".to_owned()],
        npcs: Vec::new(),
    }
}

fn added(plugin: &str, local_id: u32, place: &str, cell_of_other: bool) -> NavmeshChanges {
    NavmeshChanges {
        deleted: Vec::new(),
        plugin: plugin.to_owned(),
        navmeshes: Vec::new(),
        connected: Vec::new(),
        added: vec![AddedNavmesh {
            id: id(plugin, local_id),
            place: Some(place.to_owned()),
            cell_of_other,
        }],
    }
}

#[test]
fn the_places_read_are_where_a_mods_own_mesh_may_lie_over_another() {
    let changed = NavmeshChanges {
        deleted: Vec::new(),
        plugin: "Rugs.esp".to_owned(),
        navmeshes: vec![NavmeshChange {
            id: id("tower.esp", 0x10),
            place: Some("TowerHall".to_owned()),
            doors: None,
        }],
        connected: Vec::new(),
        added: Vec::new(),
    };
    let facts = Facts {
        navmeshes: NavmeshFacts {
            changes: vec![
                // A cell of the game.
                added("Tavern.esp", 0x800, INN, true),
                // A mod's own cell, nobody else there.
                added("Tower.esp", 0x800, "TowerCellar", false),
                // A mod's own cell, where another mod changes a mesh.
                added("Tower.esp", 0x801, "TowerHall", false),
                changed,
                // Mod Mallet's own plugin of paths is never read.
                added("Mine - Mod Mallet Paths.esp", 0x800, "Mine", true),
            ],
            ..NavmeshFacts::default()
        },
        ..Facts::default()
    };

    let places = places_to_read(&facts);

    assert_eq!(
        places,
        vec![
            inn(),
            PathLocation::Interior {
                cell: "TowerHall".to_owned()
            },
        ]
    );
}

#[test]
fn the_finding_names_the_pair_and_its_places() {
    let facts = Facts {
        plugins: vec![plugin("Skyrim.esm"), plugin("Tavern.esp")],
        navmeshes: NavmeshFacts {
            changes: vec![added("Tavern.esp", 0x800, INN, true)],
            between: Some(read(vec![
                game_floor(),
                square(id("tavern.esp", 0x800), "Tavern.esp", [200, 200, 30], 400),
            ])),
            ..NavmeshFacts::default()
        },
        ..Facts::default()
    };
    let context = Context::new(&facts, &NoModSource);

    let findings: Vec<Finding> = run_all(&context)
        .into_iter()
        .filter(|finding| finding.kind == kinds::NAVMESHES_PATHS_STACKED.id)
        .collect();

    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(
        finding.args.get("first"),
        Some(&ArgValue::Text("Tavern.esp".to_owned()))
    );
    assert_eq!(
        finding.args.get("second"),
        Some(&ArgValue::Text("Skyrim.esm".to_owned()))
    );
    assert_eq!(
        finding.args.get("game"),
        Some(&ArgValue::Text("yes".to_owned()))
    );
    assert_eq!(finding.args.get("count"), Some(&ArgValue::Number(1)));
    assert_eq!(
        finding.args.get("places"),
        Some(&ArgValue::Text(INN.to_owned()))
    );
    let page = stacks(&context);
    assert_eq!(page.len(), 1);
    assert_eq!(page[0].finding, finding.id.to_string());
}

fn any_shape() -> impl Strategy<Value = NavmeshShape> {
    (
        prop::collection::vec(prop::array::uniform3(-5000..5000i32), 0..8),
        prop::collection::vec(prop::array::uniform3(0..10u32), 0..8),
        prop::sample::select(vec!["Skyrim.esm", "A.esp", "B.esp"]),
        0..3u32,
    )
        .prop_map(|(vertices, triangles, plugin, mesh)| {
            let edges = triangles
                .iter()
                .map(|_| {
                    [
                        Beyond::Nothing,
                        Beyond::Triangle(0),
                        Beyond::Link {
                            navmesh: id("skyrim.esm", 0x10 + mesh),
                            triangle: 1,
                        },
                    ]
                })
                .collect();
            NavmeshShape {
                id: id("skyrim.esm", 0x10 + mesh),
                plugin: plugin.to_owned(),
                used: true,
                place: Place::Interior {
                    cell: id("skyrim.esm", 0x20),
                },
                place_name: Some(INN.to_owned()),
                vertices,
                triangles,
                edges,
                doors: Vec::new(),
            }
        })
}

proptest! {
    #[test]
    fn never_panics_on_any_paths(shapes in prop::collection::vec(any_shape(), 0..5)) {
        let _ = stacks_at(&read(shapes), &inn());
    }
}
