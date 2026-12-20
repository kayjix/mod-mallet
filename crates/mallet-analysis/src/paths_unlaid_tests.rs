use mallet_core::facts::PluginFacts;
use mallet_core::facts::navmeshes::{
    AddedNavmesh, BetweenMods, Beyond, NavmeshChanges, NavmeshFacts, NearHidden,
};
use mallet_core::facts::objects::{Bounds, ObjectFacts, PlaceName};
use mallet_core::{ArgValue, NoModSource};
use proptest::prelude::*;

use super::*;
use crate::run_all;

const INN: &str = "Inn";

fn id(plugin: &str, local_id: u32) -> RecordId {
    RecordId::new(plugin, local_id)
}

fn cell() -> RecordId {
    id("skyrim.esm", 0x20)
}

fn inn() -> PathLocation {
    PathLocation::Interior {
        cell: INN.to_owned(),
    }
}

/// The game's floor of the inn: 1,024 units square at height 0, in
/// squares of 128, two triangles each.
fn floor() -> NavmeshShape {
    let (step, count) = (128, 8);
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
            triangles.push([
                at(column, row),
                at(column + 1, row),
                at(column + 1, row + 1),
            ]);
            triangles.push([
                at(column, row),
                at(column + 1, row + 1),
                at(column, row + 1),
            ]);
        }
    }
    NavmeshShape {
        id: id("skyrim.esm", 0x10),
        plugin: "Skyrim.esm".to_owned(),
        used: true,
        place: Place::Interior { cell: cell() },
        place_name: Some(INN.to_owned()),
        edges: vec![[Beyond::Nothing, Beyond::Nothing, Beyond::Nothing]; triangles.len()],
        vertices,
        triangles,
        doors: Vec::new(),
    }
}

fn base(local_id: u32, kind: BaseKind, bounds: Bounds) -> BaseObject {
    BaseObject {
        id: id("Tavern.esp", local_id),
        editor_id: None,
        name: None,
        model: None,
        kind,
        solid: true,
        natural: false,
        bounds,
    }
}

fn placed(local_id: u32, base: u32, position: [i32; 3]) -> PlacedObject {
    PlacedObject {
        id: id("Tavern.esp", local_id),
        plugin: "Tavern.esp".to_owned(),
        base: id("Tavern.esp", base),
        place: Place::Interior { cell: cell() },
        position,
        rotation: [0, 0, 0],
        scale: 1000,
        persistent: false,
        large: false,
        moved: None,
    }
}

fn plugin(name: &str, masters: &[&str]) -> PluginFacts {
    PluginFacts {
        name: name.to_owned(),
        path: GamePath::new("data").join(name),
        masters: masters.iter().map(|master| (*master).to_owned()).collect(),
        npcs: Vec::new(),
    }
}

/// The inn with Tavern.esp's objects and nothing else changed.
fn facts(objects: Vec<PlacedObject>, bases: Vec<BaseObject>) -> Facts {
    Facts {
        plugins: vec![
            plugin("Skyrim.esm", &[]),
            plugin("Tavern.esp", &["Skyrim.esm"]),
        ],
        objects: ObjectFacts {
            placed: objects,
            bases,
            place_names: vec![PlaceName {
                id: cell(),
                editor_id: INN.to_owned(),
            }],
            ..ObjectFacts::default()
        },
        navmeshes: NavmeshFacts {
            between: Some(BetweenMods {
                near: NearHidden {
                    navmeshes: vec![floor()],
                    ground: Vec::new(),
                },
                destinations: Vec::new(),
                official: vec!["Skyrim.esm".to_owned()],
            }),
            ..NavmeshFacts::default()
        },
        ..Facts::default()
    }
}

/// A wall 512 long, 16 thick, 200 high across the middle of the floor.
fn wall() -> (PlacedObject, BaseObject) {
    (
        placed(0x800, 0x801, [512, 520, 0]),
        base(
            0x801,
            BaseKind::Static,
            Bounds {
                min: [-256, -8, 0],
                max: [256, 8, 200],
            },
        ),
    )
}

#[test]
fn a_wall_a_mod_placed_on_the_games_paths_is_told() {
    let (wall, base) = wall();
    let facts = facts(vec![wall], vec![base]);
    assert_eq!(places_to_read(&facts), vec![inn()]);
    let context = Context::new(&facts, &NoModSource);

    let places = unlaid(&context);

    assert_eq!(places.len(), 1);
    let place = &places[0];
    assert_eq!(place.place, INN);
    assert_eq!(place.plugin, "Tavern.esp");
    assert_eq!(
        place.objects,
        vec![ObjectRef {
            plugin: "tavern.esp".to_owned(),
            local_id: 0x800
        }]
    );
    assert!(place.blocked > 0);
    assert!(place.blocked_square_metres > 2);
    assert_eq!(place.ground_square_metres, 0);
    assert_eq!(place.unmeasured, 0);
    assert_eq!(
        place.triangles.len(),
        usize::try_from(place.blocked).unwrap()
    );

    let findings: Vec<Finding> = run_all(&context)
        .into_iter()
        .filter(|finding| finding.kind == kinds::NAVMESHES_OBJECTS_WITHOUT_PATHS.id)
        .collect();
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(
        finding.args.get("plugin"),
        Some(&ArgValue::Text("Tavern.esp".to_owned()))
    );
    assert_eq!(finding.args.get("count"), Some(&ArgValue::Number(1)));
    assert_eq!(finding.args.get("objects"), Some(&ArgValue::Number(1)));
    assert_eq!(finding.args.get("unmeasured"), Some(&ArgValue::Number(0)));
    assert_eq!(
        finding.args.get("places"),
        Some(&ArgValue::Text(INN.to_owned()))
    );
    assert_eq!(place.finding, finding.id.to_string());
}

#[test]
fn a_raised_stage_without_paths_is_ground_without_paths() {
    // 384 units square, 32 high, at the floor's east edge: half of it
    // beyond the paths, where nothing covers it.
    let stage = placed(0x810, 0x811, [1100, 512, 0]);
    let stage_base = base(
        0x811,
        BaseKind::Static,
        Bounds {
            min: [-192, -192, 0],
            max: [192, 192, 32],
        },
    );
    let facts = facts(vec![stage], vec![stage_base]);
    let context = Context::new(&facts, &NoModSource);

    let places = unlaid(&context);

    assert_eq!(places.len(), 1);
    // Outside the floor's paths the stage's top is ground without paths.
    assert!(places[0].ground_square_metres > 2);
}

#[test]
fn a_thing_too_large_to_measure_is_told_as_not_measured() {
    // 14,000 units square (more points than are looked at), far from the
    // floor's paths: it stands in no triangle, and what ground it carries
    // is not known.
    let deck = placed(0x820, 0x821, [40_000, 40_000, 0]);
    let deck_base = base(
        0x821,
        BaseKind::Static,
        Bounds {
            min: [-7000, -7000, 0],
            max: [7000, 7000, 32],
        },
    );
    let facts = facts(vec![deck], vec![deck_base]);
    let context = Context::new(&facts, &NoModSource);

    let places = unlaid(&context);

    // Told, though nothing of it could be counted: not measured is not none.
    assert_eq!(places.len(), 1);
    let place = &places[0];
    assert_eq!(place.unmeasured, 1);
    assert_eq!(place.blocked, 0);
    assert_eq!(place.ground_square_metres, 0);
    assert_eq!(place.objects.len(), 1);

    // The finding says so too: its square metres leave the thing out.
    let findings: Vec<Finding> = run_all(&context)
        .into_iter()
        .filter(|finding| finding.kind == "navmeshes.objects-without-paths")
        .collect();
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0].args.get("unmeasured"),
        Some(&ArgValue::Number(1))
    );
    assert_eq!(findings[0].args.get("metres"), Some(&ArgValue::Number(0)));
}

#[test]
fn a_mod_that_laid_paths_in_the_place_is_not_told() {
    let (wall, base) = wall();
    let mut facts = facts(vec![wall], vec![base]);
    facts.navmeshes.changes = vec![NavmeshChanges {
        deleted: Vec::new(),
        plugin: "Tavern.esp".to_owned(),
        navmeshes: Vec::new(),
        connected: Vec::new(),
        added: vec![AddedNavmesh {
            id: id("Tavern.esp", 0x900),
            place: Some(INN.to_owned()),
            cell_of_other: true,
        }],
    }];
    assert_eq!(places_to_read(&facts), Vec::new());
    assert_eq!(unlaid(&Context::new(&facts, &NoModSource)), Vec::new());
}

#[test]
fn a_patch_built_on_the_mod_that_lays_its_paths_counts_for_it() {
    let (wall, base) = wall();
    let mut facts = facts(vec![wall], vec![base]);
    facts
        .plugins
        .push(plugin("Tavern Paths.esp", &["Skyrim.esm", "Tavern.esp"]));
    facts.navmeshes.changes = vec![NavmeshChanges {
        deleted: Vec::new(),
        plugin: "Tavern Paths.esp".to_owned(),
        navmeshes: vec![mallet_core::facts::navmeshes::NavmeshChange {
            id: id("skyrim.esm", 0x10),
            place: Some(INN.to_owned()),
            doors: None,
        }],
        connected: Vec::new(),
        added: Vec::new(),
    }];
    assert_eq!(places_to_read(&facts), Vec::new());
}

#[test]
fn small_things_doors_and_trees_are_not_in_the_way() {
    let small = base(
        0x821,
        BaseKind::Static,
        Bounds {
            min: [-20, -20, 0],
            max: [20, 20, 80],
        },
    );
    let door = base(
        0x823,
        BaseKind::Door,
        Bounds {
            min: [-64, -8, 0],
            max: [64, 8, 200],
        },
    );
    let tree = base(
        0x825,
        BaseKind::Tree,
        Bounds {
            min: [-200, -200, 0],
            max: [200, 200, 800],
        },
    );
    let facts = facts(
        vec![
            placed(0x820, 0x821, [512, 512, 0]),
            placed(0x822, 0x823, [512, 512, 0]),
            placed(0x824, 0x825, [512, 512, 0]),
        ],
        vec![small, door, tree],
    );
    assert_eq!(places_to_read(&facts), Vec::new());
}

#[test]
fn an_object_beside_the_paths_is_not_told() {
    // A wall well away from the floor.
    let far = placed(0x830, 0x801, [3000, 3000, 0]);
    let (_, base) = wall();
    let facts = facts(vec![far], vec![base]);
    assert_eq!(unlaid(&Context::new(&facts, &NoModSource)), Vec::new());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Whatever a mod places and wherever, looking at it never panics.
    #[test]
    fn never_panics_on_any_objects(
        objects in prop::collection::vec(
            (
                prop::array::uniform3(-3000i32..3000),
                prop::array::uniform3(-1000i32..1000),
                prop::array::uniform3(-500i32..500),
                0i32..5000,
            ),
            0..5,
        ),
    ) {
        let mut placed_objects = Vec::new();
        let mut bases = Vec::new();
        for (index, (position, min, size, scale)) in objects.into_iter().enumerate() {
            let number = u32::try_from(index).unwrap() * 2 + 0x900;
            let mut object = placed(number, number + 1, position);
            object.rotation = [0, 0, scale];
            object.scale = scale;
            placed_objects.push(object);
            let max = [0, 1, 2].map(|axis| min[axis] + size[axis]);
            bases.push(base(number + 1, BaseKind::Static, Bounds { min, max }));
        }
        let facts = facts(placed_objects, bases);
        let _ = places_to_read(&facts);
        let _ = unlaid(&Context::new(&facts, &NoModSource));
    }
}

#[test]
fn an_effect_with_the_largest_box_there_is_is_no_shape() {
    // As `DBM_Wisps` of Legacy of the Dragonborn: its model gives nothing
    // to read, its box is the largest a record can give.
    let wisps = base(
        0x861,
        BaseKind::Static,
        Bounds {
            min: [-32_768, -32_768, -32_768],
            max: [32_767, 32_767, 32_767],
        },
    );
    let facts = facts(vec![placed(0x860, 0x861, [512, 512, 0])], vec![wisps]);
    assert_eq!(places_to_read(&facts), Vec::new());
}
