//! Made up: the game's paths in Tamriel 0,0 are a strip of five squares
//! along x. House.esp lengthens the strip to eight squares, up to its
//! house, whose door and bed stand at the far end. Paths.esp, made
//! without House.esp, carries a version of its own.

use mallet_core::facts::navmeshes::{Beyond, NearHidden};
use mallet_core::reach::DestinationKind;

use super::*;

pub(crate) fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

/// The worldspace.
pub(crate) fn tamriel() -> Place {
    Place::Exterior {
        worldspace: id("skyrim.esm", 0x3C),
    }
}

/// The mesh 0x10 in `plugin`'s version: a strip of `count` squares, two
/// triangles each, along x from 0, each 100 units wide, in Tamriel 0,0.
pub(crate) fn strip(plugin: &str, count: i32, used: bool) -> NavmeshShape {
    let mut vertices = Vec::new();
    for i in 0..=count {
        vertices.push([i * 100, 0, 0]);
        vertices.push([i * 100, 100, 0]);
    }
    let mut triangles = Vec::new();
    for i in 0..count {
        let a = u32::try_from(i * 2).unwrap();
        triangles.push([a, a + 2, a + 3]);
        triangles.push([a, a + 3, a + 1]);
    }
    let mut shape = NavmeshShape {
        id: id("skyrim.esm", 0x10),
        plugin: plugin.to_owned(),
        used,
        place: tamriel(),
        place_name: Some("Tamriel 0,0".to_owned()),
        vertices,
        triangles,
        edges: Vec::new(),
        doors: Vec::new(),
    };
    shape.edges = joined(&shape);
    shape
}

/// Edges joining triangles that share two corners.
fn joined(shape: &NavmeshShape) -> Vec<[Beyond; 3]> {
    let side = |triangle: &[u32; 3], edge: usize| {
        let mut side = [triangle[edge], triangle[(edge + 1) % 3]];
        side.sort_unstable();
        side
    };
    shape
        .triangles
        .iter()
        .enumerate()
        .map(|(index, triangle)| {
            let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
            for (edge, slot) in edges.iter_mut().enumerate() {
                let wanted = side(triangle, edge);
                if let Some(other) = shape.triangles.iter().enumerate().position(|(at, other)| {
                    at != index && (0..3).any(|edge| side(other, edge) == wanted)
                }) {
                    *slot = Beyond::Triangle(u32::try_from(other).unwrap());
                }
            }
            edges
        })
        .collect()
}

/// A place characters walk to, placed by House.esp.
pub(crate) fn destination(
    local_id: u32,
    kind: DestinationKind,
    position: [i32; 3],
) -> PlacedDestination {
    PlacedDestination {
        id: id("house.esp", local_id),
        plugin: "House.esp".to_owned(),
        kind,
        name: None,
        spoken: false,
        place: tamriel(),
        position,
        leads_to: None,
    }
}

/// The house's door, its triangle in House.esp's version the last one.
pub(crate) fn door() -> RecordId {
    id("house.esp", 0x0800)
}

/// House.esp's version: eight squares, the door on the last triangle.
pub(crate) fn house() -> NavmeshShape {
    let mut shape = strip("House.esp", 8, false);
    shape.doors.push((15, door()));
    shape
}

/// What was read: the game's, House.esp's and `winner`'s versions, the
/// door at the end of House.esp's strip and its bed beside it.
pub(crate) fn read(winner: NavmeshShape) -> BetweenMods {
    BetweenMods {
        near: NearHidden {
            navmeshes: vec![strip("Skyrim.esm", 5, false), house(), winner],
            ground: Vec::new(),
        },
        destinations: vec![
            destination(0x0800, DestinationKind::Door, [790, 50, 0]),
            destination(0x0801, DestinationKind::Furniture, [760, 20, 0]),
        ],
        official: vec!["Skyrim.esm".to_owned()],
    }
}

fn builds_on(plugin: &str, master: &str) -> bool {
    master.eq_ignore_ascii_case("skyrim.esm") && !plugin.eq_ignore_ascii_case(master)
}

fn here() -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 0,
        y: 0,
    }
}

#[test]
fn a_door_and_a_bed_the_winner_no_longer_reaches_are_lost() {
    // Paths.esp carries the game's five squares: the house's end is gone.
    let read = read(strip("Paths.esp", 5, true));
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);

    let PathState::Broken { loser, lost } = &diagnosis.state else {
        panic!("expected broken, got {:?}", diagnosis.state);
    };
    assert_eq!(loser, "House.esp");
    let found: Vec<(LostHow, u32)> = lost
        .iter()
        .map(|place| (place.how, place.destination.object.local_id))
        .collect();
    // The door first, once, though its ground is gone too.
    assert_eq!(
        found,
        vec![(LostHow::DoorUnused, 0x0800), (LostHow::Gone, 0x0801)]
    );
    assert_eq!(
        lost.first()
            .and_then(|place| place.destination.cell.clone()),
        Some("Tamriel 0,0".to_owned())
    );
    assert_eq!(diagnosis.lost_by.get("House.esp"), Some(&2));
    // The winner carries the game's paths unchanged: a repair is offered.
    assert!(diagnosis.repairable);
}

#[test]
fn a_winner_that_still_leads_everywhere_works() {
    // Paths.esp made its own version, as long as House.esp's, but without
    // the door entry on the last triangle: the bed is still reached; the
    // door, which House.esp added, is not used.
    let mut winner = strip("Paths.esp", 8, true);
    let without_entry = read(winner.clone());
    let diagnosis =
        Around::new(&without_entry).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    let PathState::Broken { lost, .. } = &diagnosis.state else {
        panic!("expected the door lost, got {:?}", diagnosis.state);
    };
    assert_eq!(lost.len(), 1);
    assert_eq!(
        lost.first().map(|place| place.how),
        Some(LostHow::DoorUnused)
    );

    // With the door entry as well, nothing is lost.
    winner.doors.push((15, door()));
    let read = read(winner);
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    assert_eq!(diagnosis.state, PathState::Works);
    assert!(diagnosis.lost_by.is_empty());
}

#[test]
fn a_bed_a_step_farther_from_the_paths_is_not_lost() {
    // Paths.esp's strip ends at x = 700: the bed at 760 is 60 units from
    // its last triangle, farther than from House.esp's, but still used.
    let mut read = read(strip("Paths.esp", 7, true));
    read.destinations
        .retain(|place| place.kind != DestinationKind::Door);
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    assert_eq!(diagnosis.state, PathState::Works);
}

#[test]
fn a_mesh_of_another_cell_or_not_read_is_unchecked() {
    let read = read(strip("Paths.esp", 5, true));
    let around = Around::new(&read);
    let elsewhere = PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 5,
        y: 5,
    };
    let diagnosis = around.diagnose(&id("skyrim.esm", 0x10), &elsewhere, &builds_on);
    assert_eq!(diagnosis.state, PathState::Unchecked);
    let diagnosis = around.diagnose(&id("skyrim.esm", 0x99), &here(), &builds_on);
    assert_eq!(diagnosis.state, PathState::Unchecked);
}

#[test]
fn a_winner_made_with_the_loser_loses_nothing() {
    let read = read(strip("House Extended.esp", 5, true));
    let built_on_house = |plugin: &str, master: &str| {
        builds_on(plugin, master)
            || (plugin.eq_ignore_ascii_case("house extended.esp")
                && master.eq_ignore_ascii_case("house.esp"))
    };
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &built_on_house);
    assert_eq!(diagnosis.state, PathState::Works);
}

proptest::proptest! {
    #[test]
    fn looking_at_any_mesh_never_panics(
        count in 0..10i32,
        loser_count in 0..10i32,
        door_at in 0..40u32,
        x in -9000..9000i32,
        y in -9000..9000i32,
        place in ".{0,20}",
    ) {
        let mut loser = strip("House.esp", loser_count, false);
        loser.doors.push((door_at, door()));
        let mut read = read(strip("Paths.esp", count, true));
        if let Some(version) = read.near.navmeshes.get_mut(1) {
            *version = loser;
        }
        read.destinations.push(destination(0x0802, DestinationKind::IdleMarker, [x, y, 0]));
        let around = Around::new(&read);
        let _ = around.diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
        if let Some(location) = PathLocation::parse(&place) {
            let _ = around.diagnose(&id("skyrim.esm", 0x10), &location, &builds_on);
        }
    }
}

#[test]
fn a_place_the_winner_placed_itself_is_not_lost_to_a_loser() {
    // The bed is Paths.esp's own, at the end of the house's strip: Paths.esp
    // cut it off in its own version. House.esp, made without Paths.esp,
    // could not know it; only House.esp's door counts.
    let mut read = read(strip("Paths.esp", 5, true));
    if let Some(bed) = read.destinations.get_mut(1) {
        bed.id = id("paths.esp", 0x0801);
        bed.plugin = "Paths.esp".to_owned();
    }
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    let PathState::Broken { lost, .. } = &diagnosis.state else {
        panic!("{:?}", diagnosis.state);
    };
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(
        lost.iter()
            .all(|place| place.destination.object.plugin == "house.esp")
    );
}

#[test]
fn a_version_that_changed_nothing_is_no_loser() {
    // Copy.esp saved the game's five squares again unchanged, and Paths.esp
    // carries the same five: nothing of Copy.esp's is lost.
    let mut read = read(strip("Paths.esp", 5, true));
    read.near.navmeshes = vec![
        strip("Skyrim.esm", 5, false),
        strip("Copy.esp", 5, false),
        strip("Paths.esp", 5, true),
    ];
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    assert_eq!(diagnosis.state, PathState::Works);
    assert_eq!(diagnosis.unchanged, vec!["Copy.esp".to_owned()]);
}

/// `read` with the house's door leading into the house, a cell not read:
/// characters who reach it step through it.
fn with_load_door(mut read: BetweenMods) -> BetweenMods {
    if let Some(door) = read.destinations.first_mut() {
        door.leads_to = Some(id("house.esp", 0x0900));
    }
    read
}

/// Paths.esp's version laid again: eight squares as long as House.esp's,
/// but `rise` units higher, so that no triangle has House.esp's corners,
/// and without the door entry.
fn re_laid(rise: i32) -> NavmeshShape {
    let mut winner = strip("Paths.esp", 8, true);
    for corner in &mut winner.vertices {
        corner[2] += rise;
    }
    winner
}

#[test]
fn a_door_on_the_triangle_that_now_lies_there_is_proved() {
    let read = with_load_door(read(re_laid(10)));
    let diagnosis = Around::new(&read).diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    let PathState::Broken { lost, .. } = &diagnosis.state else {
        panic!("{:?}", diagnosis.state);
    };
    assert_eq!(
        lost.iter().map(|place| place.how).collect::<Vec<_>>(),
        vec![LostHow::DoorUnused]
    );
    // The door goes onto Paths.esp's last triangle, and characters walk
    // through it there.
    assert!(diagnosis.repairable);
}

#[test]
fn a_door_characters_would_not_reach_is_left_out() {
    // The last square of Paths.esp's version joins nothing: the door's
    // triangle there leads on only to its neighbour in the same square.
    let mut winner = re_laid(10);
    for edges in winner.edges.iter_mut().take(14) {
        for edge in edges.iter_mut() {
            if matches!(edge, Beyond::Triangle(14 | 15)) {
                *edge = Beyond::Nothing;
            }
        }
    }
    for edges in winner.edges.iter_mut().skip(14) {
        for edge in edges.iter_mut() {
            if matches!(edge, Beyond::Triangle(at) if *at < 14) {
                *edge = Beyond::Nothing;
            }
        }
    }
    let read = with_load_door(read(winner));
    let around = Around::new(&read);
    let diagnosis = around.diagnose(&id("skyrim.esm", 0x10), &here(), &builds_on);
    assert!(matches!(diagnosis.state, PathState::Broken { .. }));
    assert!(!diagnosis.repairable);
}

/// What the scan reads where Mod Mallet's plugin of paths carries `own` as
/// its version of the mesh, made with every loser's.
fn read_repaired(own: NavmeshShape) -> BetweenMods {
    let mut read = with_load_door(read(strip("Paths.esp", 5, false)));
    read.near.navmeshes.push(own);
    read
}

/// The name of a patch's plugin of paths.
const OWN: &str = "Patch - Mod Mallet Paths.esp";

#[test]
fn a_repair_that_holds_leaves_nothing_lost() {
    let mut own = house();
    own.plugin = OWN.to_owned();
    own.used = true;
    let read = read_repaired(own);
    let around = Around::new(&read);
    let still = around.still_lost(&id("skyrim.esm", 0x10), &here(), OWN, &builds_on);
    assert_eq!(still, Some(Vec::new()));
}

#[test]
fn a_repair_that_holds_in_part_says_what_is_still_lost() {
    // The plugin of paths brings the strip back to the bed, not the door.
    let mut own = strip(OWN, 8, true);
    own.doors.clear();
    let repaired = read_repaired(own);
    let around = Around::new(&repaired);
    let still = around
        .still_lost(&id("skyrim.esm", 0x10), &here(), OWN, &builds_on)
        .unwrap_or_default();
    assert_eq!(
        still
            .iter()
            .map(|place| (place.how, place.destination.object.local_id))
            .collect::<Vec<_>>(),
        vec![(LostHow::DoorUnused, 0x0800)]
    );
    // Not read with the plugin: nothing is known.
    let plain = read(strip("Paths.esp", 5, true));
    let around = Around::new(&plain);
    assert_eq!(
        around.still_lost(&id("skyrim.esm", 0x10), &here(), OWN, &builds_on),
        None
    );
}

/// A mesh beside the strip, of its own: one square by `plugin`.
fn beside(local_id: u32, plugin: &str, used: bool) -> NavmeshShape {
    NavmeshShape {
        id: id("skyrim.esm", local_id),
        used,
        ..strip(plugin, 1, used)
    }
}

#[test]
fn the_diagnosis_and_the_check_of_a_repair_take_the_same_meshes_around() {
    // 0x20: the game's version and a mod's, which the game uses. 0x21: a
    // mod's, and the plugin of paths over it. 0x22: versions none of which
    // the game uses (its last one could not be read). 0x23: only the plugin
    // of paths has it.
    let shapes = [
        beside(0x20, "Skyrim.esm", false),
        beside(0x21, "Skyrim.esm", false),
        beside(0x22, "Skyrim.esm", false),
        beside(0x20, "House.esp", true),
        beside(0x21, "House.esp", false),
        beside(0x10, "House.esp", false),
        beside(0x21, OWN, true),
        beside(0x23, OWN, true),
        beside(0x10, OWN, true),
    ];
    let all: Vec<&NavmeshShape> = shapes.iter().collect();
    let around = neighbours_of(&all, &id("skyrim.esm", 0x10));
    let named: Vec<(u32, &str)> = around
        .iter()
        .map(|shape| (shape.id.local_id, shape.plugin.as_str()))
        .collect();
    assert_eq!(named, vec![(0x20, "House.esp"), (0x21, "House.esp")]);

    // Without the plugin of paths, as the diagnosis reads: the same.
    let mut plain: Vec<NavmeshShape> = shapes
        .iter()
        .filter(|shape| shape.plugin != OWN)
        .cloned()
        .collect();
    for (local_id, plugin) in [(0x21, "House.esp")] {
        for shape in &mut plain {
            if shape.id.local_id == local_id && shape.plugin == plugin {
                shape.used = true;
            }
        }
    }
    let all: Vec<&NavmeshShape> = plain.iter().collect();
    let diagnosed: Vec<(u32, &str)> = neighbours_of(&all, &id("skyrim.esm", 0x10))
        .iter()
        .map(|shape| (shape.id.local_id, shape.plugin.as_str()))
        .collect();
    assert_eq!(diagnosed, named);
}
