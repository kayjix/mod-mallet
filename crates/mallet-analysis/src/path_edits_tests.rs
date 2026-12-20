//! Tests of the edits of the paths, on made-up meshes: two squares of two
//! triangles each on flat land in Tamriel 0,0, 400 units apart.

use mallet_core::ObjectRef;
use mallet_core::facts::navmeshes::GroundCell;
use proptest::prelude::*;

use super::*;

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

fn world() -> RecordId {
    id("skyrim.esm", 0x3C)
}

/// A square of two triangles from `x` to `x + 200` and 1000 to 1200, at
/// height `z`. Triangle 0 runs (x,1000) (x+200,1000) (x+200,1200),
/// triangle 1 (x,1000) (x+200,1200) (x,1200); they share their diagonal.
fn square(local_id: u32, x: i32, z: i32) -> NavmeshShape {
    NavmeshShape {
        id: id("skyrim.esm", local_id),
        plugin: "Skyrim.esm".to_owned(),
        used: true,
        place: Place::Exterior {
            worldspace: world(),
        },
        place_name: Some("Tamriel 0,0".to_owned()),
        vertices: vec![
            [x, 1000, z],
            [x + 200, 1000, z],
            [x + 200, 1200, z],
            [x, 1200, z],
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        edges: vec![
            [Beyond::Nothing, Beyond::Nothing, Beyond::Triangle(1)],
            [Beyond::Triangle(0), Beyond::Nothing, Beyond::Nothing],
        ],
        doors: Vec::new(),
    }
}

fn near() -> NearHidden {
    NearHidden {
        navmeshes: vec![square(0x100, 1000, 0), square(0x200, 1600, 0)],
        ground: vec![GroundCell {
            worldspace: world(),
            x: 0,
            y: 0,
            heights: vec![0; 33 * 33],
            water: None,
        }],
    }
}

fn door(local_id: u32, position: [i32; 3]) -> PlacedDestination {
    PlacedDestination {
        id: id("house.esp", local_id),
        plugin: "House.esp".to_owned(),
        kind: DestinationKind::Door,
        name: Some("House door".to_owned()),
        spoken: false,
        place: Place::Exterior {
            worldspace: world(),
        },
        position,
        leads_to: None,
    }
}

fn location() -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 0,
        y: 0,
    }
}

fn edit(tool: PathTool) -> PathEdit {
    PathEdit {
        id: "e".to_owned(),
        order: 1,
        location: location(),
        tool,
    }
}

fn edge(mesh: u32, triangle: u32, edge: u8) -> PathEdge {
    PathEdge {
        navmesh: format!("skyrim.esm:{mesh:06X}"),
        triangle,
        edge,
        corners: None,
    }
}

fn triangle(mesh: u32, triangle: u32) -> PathTriangle {
    PathTriangle {
        navmesh: format!("skyrim.esm:{mesh:06X}"),
        triangle,
        corners: None,
    }
}

fn house_door(local_id: u32) -> ObjectRef {
    ObjectRef {
        plugin: "House.esp".to_owned(),
        local_id,
    }
}

/// Whether every edge of every mesh the game uses leads nowhere or onto a
/// triangle that leads back.
fn holds_together(editor: &Editor<'_>, near: &NearHidden) -> bool {
    let used: HashMap<&RecordId, usize> = near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .map(|(index, shape)| (&shape.id, index))
        .collect();
    let work = Work {
        near,
        destinations: &[],
        used: &used,
        swimming: &[],
        ground: Ground::new(near),
        meshes: editor.edited().clone(),
        applied: Applied {
            edit: edit(PathTool::Block {
                triangles: Vec::new(),
            }),
            touched: BTreeSet::new(),
            removed: Vec::new(),
            added: Vec::new(),
            door_triangles: Vec::new(),
            doors: Vec::new(),
        },
        changed_edges: Vec::new(),
    };
    used.values().all(|index| {
        let shape = work.shape(*index).unwrap();
        (0u32..)
            .zip(&shape.triangles)
            .all(|(number, _)| (0..3).all(|edge| work.leads_back(*index, number, edge)))
    })
}

#[test]
fn two_edges_facing_each_other_are_joined_by_a_strip() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    // The first square's eastern edge and the second's western one.
    let applied = editor
        .apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Edge {
                edge: edge(0x200, 1, 2),
            },
        }))
        .unwrap();
    // 400 units: two pieces of two triangles.
    assert_eq!(applied.added.len(), 4);
    assert!(applied.added.iter().all(|(mesh, _)| *mesh == 0));
    assert_eq!(applied.touched, BTreeSet::from([0, 1]));
    let first = &editor.edited()[&0].after;
    // The first square's edge leads onto the strip, the second's by a link.
    assert_eq!(first.edges[0][1], Beyond::Triangle(2));
    let second = &editor.edited()[&1].after;
    assert!(matches!(
        &second.edges[1][2],
        Beyond::Link { navmesh, .. } if *navmesh == id("skyrim.esm", 0x100)
    ));
    assert!(holds_together(&editor, &near));
    // The stored edit names the edges by their corners.
    let PathTool::Connect { from, .. } = &applied.edit.tool else {
        panic!("not a connection");
    };
    assert_eq!(from.corners, Some([[1200, 1000, 0], [1200, 1200, 0]]));
}

#[test]
fn edges_are_joined_only_when_open_and_facing() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    // The diagonal leads onto the other triangle.
    assert_eq!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 2),
            to: ConnectTo::Edge {
                edge: edge(0x200, 1, 2)
            },
        })),
        Err(PathEditRefusal::EdgeNotOpen)
    );
    // Both eastern edges: a strip between them would twist.
    assert_eq!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Edge {
                edge: edge(0x200, 0, 1)
            },
        })),
        Err(PathEditRefusal::EdgesDoNotFace)
    );
    assert!(editor.edited().is_empty());
}

#[test]
fn a_strip_longer_than_a_small_repair_is_refused() {
    let mut near = near();
    near.navmeshes[1] = square(0x200, 3600, 0);
    let mut editor = Editor::new(&near, &[]);
    let refused = editor.apply(&edit(PathTool::Connect {
        from: edge(0x100, 0, 1),
        to: ConnectTo::Edge {
            edge: edge(0x200, 1, 2),
        },
    }));
    assert!(matches!(
        refused,
        Err(PathEditRefusal::TooLarge { most: 2048, .. })
    ));
}

#[test]
fn a_strip_up_a_wall_is_too_steep() {
    let mut near = near();
    near.navmeshes[1] = square(0x200, 1300, 600);
    near.ground.clear();
    let mut editor = Editor::new(&near, &[]);
    assert_eq!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Edge {
                edge: edge(0x200, 1, 2),
            },
        })),
        Err(PathEditRefusal::TooSteep)
    );
}

#[test]
fn blocked_triangles_lead_nowhere_and_lose_their_doors() {
    let mut near = near();
    near.navmeshes[0].doors.push((1, id("house.esp", 0x800)));
    let mut editor = Editor::new(&near, &[]);
    let applied = editor
        .apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x100, 1)],
        }))
        .unwrap();
    assert_eq!(applied.removed, vec![(0, 1)]);
    assert_eq!(applied.doors, vec![id("house.esp", 0x800)]);
    let mesh = &editor.edited()[&0];
    assert_eq!(mesh.after.edges[0][2], Beyond::Nothing);
    assert_eq!(
        mesh.after.edges[1],
        [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]
    );
    assert_eq!(mesh.after.doors, Vec::new());
    assert!(holds_together(&editor, &near));
    // Taken out once, it cannot be taken out again.
    assert_eq!(
        editor.apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x100, 1)],
        })),
        Err(PathEditRefusal::TakenOut {
            navmesh: "skyrim.esm:000100".to_owned(),
            triangle: 1
        })
    );
    // A triangle the mesh does not have is not found.
    assert!(matches!(
        editor.apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x100, 7)],
        })),
        Err(PathEditRefusal::NotFound { .. })
    ));
}

#[test]
fn a_stored_triangle_is_found_by_its_corners() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    let mut wanted = triangle(0x100, 0);
    // Stored when it was triangle 0 with these corners; it is now 1.
    wanted.corners = Some([[1000, 1200, 0], [1000, 1000, 0], [1200, 1200, 0]]);
    let applied = editor
        .apply(&edit(PathTool::Block {
            triangles: vec![wanted],
        }))
        .unwrap();
    assert_eq!(applied.removed, vec![(0, 1)]);
}

#[test]
fn a_door_is_attached_to_the_triangle_it_stands_on() {
    let near = near();
    let doors = [door(0x800, [1150, 1050, 10]), door(0x801, [3000, 3000, 0])];
    let mut editor = Editor::new(&near, &doors);
    let applied = editor
        .apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: None,
        }))
        .unwrap();
    assert_eq!(applied.door_triangles, vec![(0, 0)]);
    assert_eq!(
        editor.edited()[&0].doors_in,
        vec![(0, id("house.esp", 0x800))]
    );
    // Once is enough.
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: None,
        })),
        Err(PathEditRefusal::DoorAttached)
    );
    // A door far from any path, and one that is not there.
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x801),
            triangle: None,
        })),
        Err(PathEditRefusal::NoTriangleNear)
    );
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x802),
            triangle: None,
        })),
        Err(PathEditRefusal::DoorNotFound)
    );
    // A picked triangle far from the door is refused.
    let doors = [door(0x800, [1150, 1050, 10])];
    let mut editor = Editor::new(&near, &doors);
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: Some(triangle(0x200, 0)),
        })),
        Err(PathEditRefusal::NoTriangleNear)
    );
}

#[test]
fn a_strip_leads_to_a_door_and_characters_step_through_it_there() {
    let near = near();
    let doors = [door(0x800, [1500, 1100, 0])];
    let mut editor = Editor::new(&near, &doors);
    let applied = editor
        .apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Door {
                door: house_door(0x800),
            },
        }))
        .unwrap();
    // 300 units: two pieces; the last piece's triangles carry the door.
    assert_eq!(applied.added.len(), 4);
    assert_eq!(applied.door_triangles.len(), 2);
    assert!(
        applied
            .door_triangles
            .iter()
            .all(|triangle| applied.added.contains(triangle))
    );
    assert!(holds_together(&editor, &near));
    // A door behind the edge is not reached from it.
    let doors = [door(0x800, [900, 1100, 0])];
    let mut editor = Editor::new(&near, &doors);
    assert_eq!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Door {
                door: house_door(0x800),
            },
        })),
        Err(PathEditRefusal::EdgesDoNotFace)
    );
}

#[test]
fn a_strip_to_a_door_close_by_is_one_triangle_that_carries_the_door() {
    let near = near();
    // 40 units beyond the middle of the edge.
    let doors = [door(0x800, [1240, 1100, 0])];
    let mut editor = Editor::new(&near, &doors);
    let applied = editor
        .apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Door {
                door: house_door(0x800),
            },
        }))
        .unwrap();
    assert_eq!(applied.added.len(), 1);
    assert_eq!(applied.door_triangles, applied.added);
    assert!(holds_together(&editor, &near));
}

#[test]
fn a_door_of_another_place_is_not_joined_to_the_paths() {
    let near = near();
    // Inside a house, at coordinates the paths outside run past.
    let inside = |position| PlacedDestination {
        place: Place::Interior {
            cell: id("house.esp", 0x900),
        },
        ..door(0x800, position)
    };
    let doors = [inside([1500, 1100, 0])];
    let mut editor = Editor::new(&near, &doors);
    assert_eq!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Door {
                door: house_door(0x800),
            },
        })),
        Err(PathEditRefusal::DoorElsewhere)
    );
    // Nor attached to a triangle picked outside, though it lies on it.
    let doors = [inside([1150, 1050, 10])];
    let mut editor = Editor::new(&near, &doors);
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: Some(triangle(0x100, 0)),
        })),
        Err(PathEditRefusal::DoorElsewhere)
    );
    // Without a picked triangle, none of its own place is near.
    assert_eq!(
        editor.apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: None,
        })),
        Err(PathEditRefusal::NoTriangleNear)
    );
    assert!(editor.edited().is_empty());
}

#[test]
fn taking_out_no_triangle_is_refused_as_nothing_selected() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    assert_eq!(
        editor.apply(&edit(PathTool::Block {
            triangles: Vec::new(),
        })),
        Err(PathEditRefusal::NothingSelected)
    );
}

#[test]
fn an_outline_between_two_paths_is_filled_on_the_land_and_joins_both() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    let applied = editor
        .apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 5],
                [1600, 1000, 5],
                [1600, 1200, 5],
                [1200, 1200, 5],
            ],
        }))
        .unwrap();
    assert_ne!(applied.added, Vec::new());
    // Both squares' facing edges lead onto the new triangles.
    let first = &editor.edited()[&0].after;
    let second = &editor.edited()[&1].after;
    assert_ne!(first.edges[0][1], Beyond::Nothing);
    assert_ne!(second.edges[1][2], Beyond::Nothing);
    // On the land.
    for (mesh, number) in &applied.added {
        let shape = &editor.edited()[mesh].after;
        let corners = corners_of(shape, *number).unwrap();
        assert!(corners.iter().all(|corner| corner[2] == 0), "{corners:?}");
    }
    assert!(holds_together(&editor, &near));
}

#[test]
fn triangles_laid_where_swimming_paths_were_taken_out_are_water() {
    let near = near();
    // The second square is a swimming stretch: both its triangles.
    let swimming = vec![BTreeSet::new(), BTreeSet::from([0, 1])];
    let mut editor = Editor::new(&near, &[]).with_swimming(&swimming);
    editor
        .apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x200, 0), triangle(0x200, 1)],
        }))
        .unwrap();
    // An outline from the first square over the hole and past it.
    let applied = editor
        .apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 0],
                [1800, 1000, 0],
                [1800, 1200, 0],
                [1200, 1200, 0],
            ],
        }))
        .unwrap();
    assert_ne!(applied.added, Vec::new());
    let mut wet = 0;
    let mut dry = 0;
    for (mesh, number) in &applied.added {
        let edited = &editor.edited()[mesh];
        let corners = corners_of(&edited.after, *number).unwrap();
        let x = corners.iter().map(|corner| corner[0]).sum::<i32>() / 3;
        let water = edited.water.contains(number);
        if x >= 1600 {
            assert!(
                water,
                "triangle {number} at {x} lies over the swimming stretch"
            );
            wet += 1;
        } else {
            assert!(!water, "triangle {number} at {x} lies on dry ground");
            dry += 1;
        }
    }
    assert!(wet > 0, "something is laid over the stretch");
    assert!(dry > 0, "and something beside it");
    // Without the flags nothing is water, as before.
    let mut plain = Editor::new(&near, &[]);
    plain
        .apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x200, 0), triangle(0x200, 1)],
        }))
        .unwrap();
    plain
        .apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 0],
                [1800, 1000, 0],
                [1800, 1200, 0],
                [1200, 1200, 0],
            ],
        }))
        .unwrap();
    assert!(plain.edited().values().all(|mesh| mesh.water.is_empty()));
}

#[test]
fn an_outline_that_joins_no_path_or_crosses_itself_is_refused() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    assert_eq!(
        editor.apply(&edit(PathTool::Fill {
            outline: vec![
                [2500, 2500, 0],
                [2700, 2500, 0],
                [2700, 2700, 0],
                [2500, 2700, 0]
            ],
        })),
        Err(PathEditRefusal::JoinsNothing)
    );
    assert_eq!(
        editor.apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 0],
                [1600, 1200, 0],
                [1600, 1000, 0],
                [1200, 1200, 0]
            ],
        })),
        Err(PathEditRefusal::BadOutline)
    );
    assert!(matches!(
        editor.apply(&edit(PathTool::Fill {
            outline: vec![[0, 0, 0], [3000, 0, 0], [3000, 3000, 0]],
        })),
        Err(PathEditRefusal::TooLarge { .. })
    ));
}

#[test]
fn an_outline_that_cuts_across_an_open_edge_is_refused() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    // East of the first square, with a spike reaching west across the
    // square's east edge (x 1200, y 1000 to 1200). Both ends of that edge
    // lie within reach of the outline, so it is to be joined, but the net
    // cannot run along it and along the spike that crosses it.
    let refused = editor.apply(&edit(PathTool::Fill {
        outline: vec![
            [1240, 960, 0],
            [1500, 960, 0],
            [1500, 1240, 0],
            [1240, 1240, 0],
            [1240, 1110, 0],
            [1100, 1100, 0],
            [1240, 1090, 0],
        ],
    }));
    assert_eq!(refused, Err(PathEditRefusal::CutsAcrossEdge));
    // A refused edit changes nothing.
    assert!(editor.edited().is_empty());
}

#[test]
fn two_points_of_an_outline_that_move_onto_one_corner_are_one_point() {
    let near = near();
    let mut editor = Editor::new(&near, &[]);
    // The last two points both lie within reach of the first square's
    // corner at 1200, 1200 and move onto it: the ring has that corner
    // once, not an edge from it to itself that no net can have.
    let applied = editor
        .apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 0],
                [1600, 1000, 0],
                [1600, 1200, 0],
                [1210, 1205, 0],
                [1195, 1190, 0],
            ],
        }))
        .unwrap();
    assert_ne!(applied.added, Vec::new());
    assert!(holds_together(&editor, &near));
    // Three points on two corners enclose nothing.
    let mut editor = Editor::new(&near, &[]);
    assert_eq!(
        editor.apply(&edit(PathTool::Fill {
            outline: vec![[1200, 1000, 0], [1205, 1195, 0], [1195, 1205, 0]],
        })),
        Err(PathEditRefusal::BadOutline)
    );
}

#[test]
fn of_two_meshes_of_a_cell_that_join_alike_the_one_read_last_gets_the_triangles() {
    // A square at the east border of cell 0,0; in cell 1,0 a square east of
    // the gap and one north of it, the same size, each with one edge along
    // the outline. The mesh preferred (the first read) lies in the other
    // cell, so nothing tells the two apart but their order.
    let mut north = square(0x300, 4196, 0);
    for vertex in &mut north.vertices {
        vertex[1] += 200;
    }
    let near = NearHidden {
        navmeshes: vec![square(0x100, 3896, 0), square(0x200, 4496, 0), north],
        ground: Vec::new(),
    };
    let run = || {
        let mut editor = Editor::new(&near, &[]);
        let applied = editor
            .apply(&edit(PathTool::Fill {
                outline: vec![
                    [4096, 1000, 0],
                    [4496, 1000, 0],
                    [4496, 1200, 0],
                    [4096, 1200, 0],
                ],
            }))
            .unwrap();
        assert!(holds_together(&editor, &near));
        (applied, editor.edited().clone())
    };
    let first = run();
    assert_ne!(first.0.added, Vec::new());
    assert!(
        first.0.added.iter().all(|(mesh, _)| *mesh == 2),
        "{:?}",
        first.0.added
    );
    // Every run starts its hash maps with other keys.
    for _ in 0..16 {
        assert_eq!(run(), first);
    }
}

#[test]
fn the_same_edits_lay_the_same_triangles_on_every_run() {
    let near = near();
    let run = || {
        let mut editor = Editor::new(&near, &[]);
        let filled = editor
            .apply(&edit(PathTool::Fill {
                outline: vec![
                    [1200, 1000, 5],
                    [1600, 1000, 5],
                    [1600, 1200, 5],
                    [1200, 1200, 5],
                ],
            }))
            .unwrap();
        (filled, editor.edited().clone())
    };
    // Every run starts its hash maps with other keys: an order taken from
    // one would differ between two of these.
    let first = run();
    for _ in 0..16 {
        assert_eq!(run(), first);
    }
}

#[test]
fn an_outline_on_a_deck_runs_between_its_points() {
    let mut near = near();
    // No land is known here: the outline was drawn on an object.
    near.ground.clear();
    near.navmeshes[1] = square(0x200, 1600, 0);
    let mut editor = Editor::new(&near, &[]);
    let applied = editor
        .apply(&edit(PathTool::Fill {
            outline: vec![
                [1200, 1000, 0],
                [1600, 1000, 0],
                [1600, 1200, 0],
                [1200, 1200, 0],
            ],
        }))
        .unwrap();
    // The four corners are those of the squares: two triangles.
    assert_eq!(applied.added.len(), 2);
    assert!(holds_together(&editor, &near));
}

#[test]
fn later_edits_build_on_earlier_ones() {
    let near = near();
    let doors = [door(0x800, [1400, 1100, 0])];
    let mut editor = Editor::new(&near, &doors);
    editor
        .apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Edge {
                edge: edge(0x200, 1, 2),
            },
        }))
        .unwrap();
    // The door stands on the strip just laid.
    let applied = editor
        .apply(&edit(PathTool::AttachDoor {
            door: house_door(0x800),
            triangle: None,
        }))
        .unwrap();
    let (mesh, number) = applied.door_triangles[0];
    assert_eq!(mesh, 0);
    assert!(number >= 2);
    // A path laid can be blocked again.
    let applied = editor
        .apply(&edit(PathTool::Block {
            triangles: vec![triangle(0x100, number)],
        }))
        .unwrap();
    assert_eq!(applied.doors, vec![id("house.esp", 0x800)]);
    assert!(holds_together(&editor, &near));
}

#[test]
fn a_path_laid_where_one_runs_already_is_refused() {
    let mut near = near();
    // A third square lies across the gap between the two.
    let mut across = square(0x300, 1300, 0);
    across.vertices = vec![
        [1300, 900, 0],
        [1500, 900, 0],
        [1500, 1300, 0],
        [1300, 1300, 0],
    ];
    near.navmeshes.push(across);
    let mut editor = Editor::new(&near, &[]);
    assert!(matches!(
        editor.apply(&edit(PathTool::Connect {
            from: edge(0x100, 0, 1),
            to: ConnectTo::Edge {
                edge: edge(0x200, 1, 2),
            },
        })),
        Err(PathEditRefusal::Overlaps { .. })
    ));
}

#[test]
fn shapes_overlap_only_when_they_reach_into_each_other() {
    let a = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]];
    let beside = [[10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0]];
    let inside = [[1.0, 1.0, 0.0], [5.0, 1.0, 0.0], [1.0, 5.0, 0.0]];
    let above = [[1.0, 1.0, 500.0], [5.0, 1.0, 500.0], [1.0, 5.0, 500.0]];
    assert!(!overlap(a, beside));
    assert!(overlap(a, inside));
    assert!(!overlap(a, above));
}

/// Picks of edges and triangles by number within the two squares, and
/// outlines near them.
fn tools() -> impl Strategy<Value = PathTool> {
    let mesh = prop_oneof![Just(0x100u32), Just(0x200u32), Just(0x999u32)];
    let edge_pick = (mesh.clone(), 0u32..6, 0u8..4).prop_map(|(m, t, e)| edge(m, t, e));
    let triangle_pick = (mesh, 0u32..6).prop_map(|(m, t)| triangle(m, t));
    let point = (800i32..2000, 800i32..1400, -50i32..50).prop_map(|(x, y, z)| [x, y, z]);
    prop_oneof![
        (edge_pick.clone(), edge_pick.clone()).prop_map(|(from, to)| PathTool::Connect {
            from,
            to: ConnectTo::Edge { edge: to }
        }),
        (edge_pick, 0x800u32..0x803).prop_map(|(from, door)| PathTool::Connect {
            from,
            to: ConnectTo::Door {
                door: house_door(door)
            }
        }),
        proptest::collection::vec(triangle_pick.clone(), 0..4)
            .prop_map(|triangles| PathTool::Block { triangles }),
        proptest::collection::vec(point, 0..8).prop_map(|outline| PathTool::Fill { outline }),
        (0x800u32..0x803, proptest::option::of(triangle_pick)).prop_map(|(door, triangle)| {
            PathTool::AttachDoor {
                door: house_door(door),
                triangle,
            }
        }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn edits_never_panic_and_leave_paths_that_hold_together(
        tools in proptest::collection::vec(tools(), 1..6)
    ) {
        let near = near();
        let doors = [
            door(0x800, [1400, 1100, 0]),
            door(0x801, [1100, 1150, 0]),
            door(0x802, [1900, 1300, 0]),
        ];
        let mut editor = Editor::new(&near, &doors);
        for tool in tools {
            let _ = editor.apply(&edit(tool));
        }
        prop_assert!(holds_together(&editor, &near));
        for mesh in editor.edited().values() {
            prop_assert_eq!(mesh.after.triangles.len(), mesh.after.edges.len());
            for corners in &mesh.after.triangles {
                prop_assert!(corners
                    .iter()
                    .all(|corner| (*corner as usize) < mesh.after.vertices.len()));
            }
        }
    }

    #[test]
    fn outlines_of_any_points_never_panic(
        outline in proptest::collection::vec(
            (-100_000i32..100_000, -100_000i32..100_000, -10_000i32..10_000)
                .prop_map(|(x, y, z)| [x, y, z]),
            0..70,
        )
    ) {
        let near = near();
        let mut editor = Editor::new(&near, &[]);
        let _ = editor.apply(&edit(PathTool::Fill { outline }));
    }
}
