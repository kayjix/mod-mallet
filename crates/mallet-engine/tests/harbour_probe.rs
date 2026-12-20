//! Probes of the real setup, read only: the Solitude harbour (near East
//! Empire Company Warehouse, Tamriel -16,22), where Mal offered to cut out
//! buried paths beside a region laid anew, and where a longboat was moved
//! while what stood on its deck stayed. They print which triangles the
//! check flags and dissolves and what a patch writes for the place
//! (`the_harbour`), how deep the paths around lie under land and water
//! (`the_deep_paths`), what the cells beside the place offer
//! (`the_cells_beside`), what stands around the moved boat
//! (`the_moved_longboat`), and what its moves left behind, the ways with
//! and without them and the patch with the moves, the region and the cut
//! (`the_left_behind`), what today's code does with the moves the settings
//! file keeps from an old version (`the_stored_moves`) and with a move made
//! today (`a_move_made_today`). The settings file is only read; patches are
//! written into a temporary folder only.
//! The things of the real setup that are probed (the plugin that holds the
//! boat, its form numbers and where it stood) are not kept in the
//! repository: they are read from the environment (see [`Reference`]).
//! Run with
//! `cargo test -p mallet-engine --release --test harbour_probe -- --ignored --nocapture`.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::chunks_exact_to_as_chunks,
    clippy::similar_names,
    clippy::many_single_char_names
)]

use std::fs;

use mallet_core::path_build::PathBuild;
use mallet_core::paths_between::{PathLocation, PathState};
use mallet_core::paths_world::{WorldChoice, WorldStep};
use mallet_core::walkway_repair::PathRepairs;
use mallet_formats_bethesda::navmesh_write::{NONE, NavmeshData};
use mallet_formats_bethesda::plugin;

/// The real things the probes look at, given by the person who runs them:
/// `MALLET_PROBE_PLUGIN` (the file name of the plugin that holds the boat),
/// `MALLET_PROBE_BOAT_IDS` (its parts as `first-last`, form numbers without
/// the load order byte), `MALLET_PROBE_DECK_ID` (one more thing on it),
/// `MALLET_PROBE_BOAT_AT` and `MALLET_PROBE_DECK_AT` (where they stood, as
/// `x,y,z`). Nothing of this is kept in the repository.
struct Reference {
    plugin: String,
    boat: std::ops::RangeInclusive<u32>,
    deck: u32,
    boat_at: [i32; 3],
    deck_at: [i32; 3],
}

impl Reference {
    fn read() -> Self {
        let get = |name: &str| {
            let value = std::env::var(name).unwrap_or_default();
            assert!(!value.is_empty(), "set {name} to run this probe");
            value
        };
        let number = |text: &str| {
            text.trim()
                .parse::<i64>()
                .unwrap_or_else(|_| panic!("{text:?} is not a number"))
        };
        let point = |name: &str| {
            let text = get(name);
            let values: Vec<i32> = text.split(',').map(|v| number(v) as i32).collect();
            let [x, y, z] = values[..] else {
                panic!("{name} must read x,y,z, not {text:?}");
            };
            [x, y, z]
        };
        let ids = get("MALLET_PROBE_BOAT_IDS");
        let (first, last) = ids
            .split_once('-')
            .unwrap_or_else(|| panic!("MALLET_PROBE_BOAT_IDS must read first-last, not {ids:?}"));
        Self {
            plugin: get("MALLET_PROBE_PLUGIN"),
            boat: number(first) as u32..=number(last) as u32,
            deck: number(&get("MALLET_PROBE_DECK_ID")) as u32,
            boat_at: point("MALLET_PROBE_BOAT_AT"),
            deck_at: point("MALLET_PROBE_DECK_AT"),
        }
    }

    /// Where the boat stood, on the ground plane.
    fn stood(&self) -> [f32; 2] {
        [self.boat_at[0] as f32, self.boat_at[1] as f32]
    }
}

fn harbour() -> PathLocation {
    PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: -16,
        y: 22,
    }
}

fn unzip(archive: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut at = 0;
    while archive.get(at..at + 4) == Some(b"PK\x03\x04".as_slice()) {
        let number = |offset: usize, size: usize| {
            archive[at + offset..at + offset + size]
                .iter()
                .rev()
                .fold(0usize, |value, byte| (value << 8) | usize::from(*byte))
        };
        let (size, name_length, extra) = (number(18, 4), number(26, 2), number(28, 2));
        let name = String::from_utf8_lossy(&archive[at + 30..at + 30 + name_length]).into_owned();
        let start = at + 30 + name_length + extra;
        files.push((name, archive[start..start + size].to_vec()));
        at = start + size;
    }
    files
}

/// Writes a patch with `repairs` into a temporary folder and prints what its
/// plugin of paths holds.
fn written(label: &str, options: &mallet_engine::ScanOptions, repairs: PathRepairs) {
    let root = tempfile::tempdir().unwrap();
    let patch = mallet_core::Patch {
        name: "Harbour Probe".to_owned(),
        repairs: Some(repairs),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    println!("\n== patch with {label}");
    let created = match mallet_engine::create_patch(&patch, &manager) {
        Ok(created) => created,
        Err(error) => {
            println!("  not written: {error}");
            return;
        }
    };
    println!(
        "  repaired {} meshes, plugins {:?}",
        created.repaired, created.plugins
    );
    for proof in &created.repair_proofs {
        println!(
            "  proof {:?} {}: {} meshes, {} written, as planned {}, lost {}",
            proof.kind,
            proof.key,
            proof.meshes,
            proof.written,
            proof.as_planned,
            proof.lost.len()
        );
    }
    let files = unzip(&fs::read(&created.path).unwrap());
    for (name, bytes) in &files {
        if !name.ends_with("Mod Mallet Paths.esp") {
            continue;
        }
        let read = plugin::read_request(
            &mut std::io::Cursor::new(bytes),
            &plugin::Request {
                flat: &[],
                nested: &[*b"WRLD"],
                nested_records: &[*b"WRLD", *b"CELL", *b"NAVM"],
                nested_overrides: &[],
            },
        )
        .unwrap();
        for record in read
            .records
            .iter()
            .filter(|each| &each.signature == b"NAVM")
        {
            let data = NavmeshData::read(record.first(b"NVNM").unwrap()).unwrap();
            let cut = data
                .triangles
                .iter()
                .filter(|triangle| triangle.edges.iter().all(|edge| *edge == NONE))
                .count();
            println!(
                "  NAVM {:08X}: {} triangles, {} with no edge leading on",
                record.form_id,
                data.triangles.len(),
                cut
            );
        }
    }
}

#[test]
#[ignore = "reads the real setup"]
fn the_harbour() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let report = mallet_engine::scan(&options).unwrap();
    let place = harbour();
    let mut lost_at: Vec<[i32; 2]> = Vec::new();
    for conflict in report
        .path_conflicts
        .iter()
        .filter(|each| each.location == place)
    {
        println!(
            "conflict: mesh {} winner {} losers {:?}",
            conflict.navmesh, conflict.winner, conflict.losers
        );
        if let PathState::Broken { lost, .. } = &conflict.state {
            for each in lost {
                println!(
                    "  lost {:?} {:?} at {:?}",
                    each.destination.kind, each.destination.name, each.destination.position
                );
                lost_at.push([each.destination.position[0], each.destination.position[1]]);
            }
        }
    }

    let check = mallet_engine::world_check(&options, &place, &report.path_stacks).unwrap();
    println!("\n== world check, fingerprint {}", check.fingerprint);
    for count in &check.buried {
        println!(
            "  mesh {}: {} triangles, {} buried, {} carried, {} protected {:?}, {} needed, {} dissolved",
            count.navmesh,
            count.triangles,
            count.buried,
            count.carried,
            count.protected,
            count.protected_by,
            count.needed,
            count.dissolved
        );
        for corners in &count.cut {
            println!("    cut {corners:?}");
        }
    }
    for graft in &check.grafts {
        println!(
            "  graft {} class {:?}: {:?}",
            graft.navmesh, graft.class, graft.fix
        );
    }
    println!(
        "  choice {:?}",
        check.choice.as_ref().map(|choice| &choice.steps)
    );

    let relay: Option<PathBuild> =
        mallet_engine::relay_proposal(&options, place.clone(), &lost_at, &[]).map(|proposal| {
            println!(
                "\n== laid anew: taken out {}, laid {}, refusal {:?}, tier {:?}",
                proposal.check.taken_out,
                proposal.check.laid,
                proposal.check.refusal,
                proposal.tier
            );
            proposal.build
        });
    let dissolve = WorldChoice {
        location: place.clone(),
        fingerprint: check.fingerprint.clone(),
        steps: vec![WorldStep::Dissolve],
    };
    if let Some(relay) = &relay {
        written(
            "the region laid anew alone",
            &options,
            PathRepairs {
                builds: vec![relay.clone()],
                ..PathRepairs::default()
            },
        );
    }
    written(
        "the cut alone",
        &options,
        PathRepairs {
            world: vec![dissolve.clone()],
            ..PathRepairs::default()
        },
    );
    if let Some(relay) = relay {
        written(
            "the region laid anew and the cut (what Do it leaves in the patch)",
            &options,
            PathRepairs {
                builds: vec![relay],
                world: vec![dissolve],
                ..PathRepairs::default()
            },
        );
    }
}

/// The boat the user moved at the harbour (nine `move:`
/// choices of the active patch, by 975 east and 420 north) and what stands
/// around it: which plugin's version of each part the game uses, where it
/// reads now, and the places, characters and markers near where it stood and
/// where it stands. `cargo test -p mallet-engine --release --test
/// harbour_probe the_moved_longboat -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_moved_longboat() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let reference = Reference::read();
    let stood = reference.stood();
    let stands = [stood[0] + 975.0, stood[1] + 420.0];
    let area = mallet_engine::area_objects(&options, "Tamriel", stood, 4096.0).unwrap();
    let moved = |plugin: &str, local_id: u32| {
        plugin.eq_ignore_ascii_case(&reference.plugin)
            && (reference.boat.contains(&local_id) || local_id == reference.deck)
    };
    let near = |at: [f32; 3]| {
        let from = |point: [f32; 2]| (at[0] - point[0]).hypot(at[1] - point[1]);
        (from(stood), from(stands))
    };
    println!("== the parts with a move choice");
    for object in &area.objects {
        if moved(&object.id.plugin, object.id.local_id) {
            println!(
                "  {}|{} game uses {} model {} at {:?}",
                object.id.plugin, object.id.local_id, object.plugin, object.model, object.position
            );
        }
    }
    println!("== places where characters do something, within 1200 of where it stood or stands");
    for place in &area.actions {
        let (a, b) = near(place.position);
        if a.min(b) <= 1200.0 {
            println!(
                "  {}|{} ({}) {:?} idle {} {:?} at {:?}: {:.0} from where it stood, {:.0} from where it stands, links {:?}",
                place.object.plugin,
                place.object.local_id,
                place.plugin,
                place.kind,
                place.idle_marker,
                place.name.as_deref().or(place.base.as_deref()),
                place.position,
                a,
                b,
                place.links
            );
        }
    }
    println!("== characters");
    for character in &area.characters {
        let (a, b) = near(character.position);
        if a.min(b) <= 1200.0 {
            println!(
                "  {}|{} ({}) {:?} at {:?}: {:.0} / {:.0}",
                character.object.plugin,
                character.object.local_id,
                character.plugin,
                character.who,
                character.position,
                a,
                b
            );
        }
    }
    println!("== markers");
    for marker in &area.markers {
        let (a, b) = near(marker.position);
        if a.min(b) <= 1200.0 {
            println!(
                "  {}|{} ({}) at {:?}: {:.0} / {:.0}",
                marker.object.plugin, marker.object.local_id, marker.plugin, marker.position, a, b
            );
        }
    }
    if let Some(lines) = mallet_engine::carried_by_boats(&options, "Tamriel", stood) {
        println!("== what the engine's rule carries");
        for line in lines {
            println!("  {line}");
        }
    }
}

/// The bytes a Base64 text holds (the standard alphabet, padded).
fn base64(text: &str) -> Vec<u8> {
    let value = |byte: u8| -> Option<u32> {
        Some(match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let mut out = Vec::new();
    let (mut held, mut bits) = (0u32, 0u32);
    for byte in text.bytes() {
        let Some(found) = value(byte) else { continue };
        held = (held << 6) | found;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((held >> bits) & 0xFF) as u8);
        }
    }
    out
}

/// How deep the paths of the harbour lie: for every mesh the game uses in
/// the cell and around it, how many triangles lie under the land (by more
/// than the 64 units of the buried rule), how many under the water and how
/// deep, and who made them. `cargo test -p mallet-engine --release --test
/// harbour_probe the_deep_paths -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_deep_paths() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let centre = [-16.0_f32 * 4096.0 + 2048.0, 22.0 * 4096.0 + 2048.0];
    let land = mallet_engine::area_land(&options, "Tamriel", centre, 6144.0).unwrap();
    let cells: std::collections::HashMap<(i32, i32), (Vec<f32>, Option<f32>)> = land
        .cells
        .iter()
        .map(|cell| {
            let heights = base64(&cell.heights)
                .chunks_exact(4)
                .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
                .collect();
            ((cell.x, cell.y), (heights, cell.water))
        })
        .collect();
    let at = |x: f64, y: f64| -> Option<(f64, Option<f64>)> {
        let (cx, cy) = ((x / 4096.0).floor(), (y / 4096.0).floor());
        let (heights, water) = cells.get(&(cx as i32, cy as i32))?;
        let (fx, fy) = ((x - cx * 4096.0) / 128.0, (y - cy * 4096.0) / 128.0);
        let (ix, iy) = ((fx.floor() as usize).min(31), (fy.floor() as usize).min(31));
        let (tx, ty) = (fx - ix as f64, fy - iy as f64);
        let point = |px: usize, py: usize| heights.get(py * 33 + px).copied().map(f64::from);
        let south = point(ix, iy)? * (1.0 - tx) + point(ix + 1, iy)? * tx;
        let north = point(ix, iy + 1)? * (1.0 - tx) + point(ix + 1, iy + 1)? * tx;
        Some((south * (1.0 - ty) + north * ty, water.map(f64::from)))
    };
    let paths = mallet_engine::area_paths(&options, "Tamriel", Some(centre), 4096.0, &[]).unwrap();
    println!(
        "cells {:?}, makers {:?}",
        paths.cells,
        paths
            .makers
            .iter()
            .map(|maker| maker.plugin.as_str())
            .collect::<Vec<_>>()
    );
    for mesh in &paths.navmeshes {
        let winner = mesh
            .versions
            .last()
            .and_then(|at| paths.makers.get(usize::from(*at)))
            .map_or("?", |maker| maker.plugin.as_str());
        let corner = |number: u32| {
            let at = number as usize * 3;
            [
                f64::from(mesh.vertices[at]),
                f64::from(mesh.vertices[at + 1]),
                f64::from(mesh.vertices[at + 2]),
            ]
        };
        let (mut buried, mut wet, mut deep, mut dry, mut unknown) = (0, 0, 0, 0, 0);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        let mut deepest_under_land = 0.0_f64;
        let mut deepest_under_water = 0.0_f64;
        for triangle in mesh.triangles.chunks_exact(3) {
            let corners = [
                corner(triangle[0]),
                corner(triangle[1]),
                corner(triangle[2]),
            ];
            let middle = [
                (corners[0][0] + corners[1][0] + corners[2][0]) / 3.0,
                (corners[0][1] + corners[1][1] + corners[2][1]) / 3.0,
                (corners[0][2] + corners[1][2] + corners[2][2]) / 3.0,
            ];
            low = low.min(middle[2]);
            high = high.max(middle[2]);
            let points = [corners[0], corners[1], corners[2], middle];
            let under: Vec<Option<f64>> = points
                .iter()
                .map(|point| at(point[0], point[1]).map(|(land, _)| land - point[2]))
                .collect();
            if under.iter().any(Option::is_none) {
                unknown += 1;
                continue;
            }
            let least = under.iter().flatten().copied().fold(f64::MAX, f64::min);
            let water = at(middle[0], middle[1]).and_then(|(_, water)| water);
            let under_water = water.map_or(0.0, |water| water - middle[2]);
            if least > 64.0 {
                buried += 1;
                deepest_under_land = deepest_under_land.max(least);
            } else if under_water > 0.0 {
                wet += 1;
                if under_water > 256.0 {
                    deep += 1;
                }
                deepest_under_water = deepest_under_water.max(under_water);
            } else {
                dry += 1;
            }
        }
        println!(
            "{} {:?} winner {}: {} triangles ({} taken out), z {:.0}..{:.0}; under the land by more than 64: {} (deepest {:.0}); under water: {} ({} deeper than 256, deepest {:.0}); dry: {}; land unknown: {}",
            mesh.navmesh,
            mesh.cell,
            winner,
            mesh.triangles.len() / 3,
            mesh.taken_out.len(),
            low,
            high,
            buried,
            deepest_under_land,
            wet,
            deep,
            deepest_under_water,
            dry,
            unknown
        );
    }
}

/// What the check offers in the cells beside the harbour, where a mod's
/// versions of the game's meshes lie thousands of units under the land.
/// `cargo test -p mallet-engine --release --test harbour_probe
/// the_cells_beside -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_cells_beside() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    for (x, y) in [(-17, 22), (-17, 23), (-16, 23), (-16, 22)] {
        let place = PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x,
            y,
        };
        let check = mallet_engine::world_check(&options, &place, &[]).unwrap();
        println!(
            "\n== Tamriel {x},{y}: choice {:?}",
            check.choice.as_ref().map(|c| &c.steps)
        );
        for count in &check.buried {
            println!(
                "  mesh {}: {} triangles, {} buried, {} carried, {} protected {:?}, {} needed, {} dissolved",
                count.navmesh,
                count.triangles,
                count.buried,
                count.carried,
                count.protected,
                count.protected_by,
                count.needed,
                count.dissolved
            );
        }
    }
}

/// The nine moves the active patch holds at the harbour (the longboat's
/// eight parts and a piece of the dock, 975 east and 420 north).
fn harbour_moves(reference: &Reference) -> Vec<mallet_core::moves::ObjectMove> {
    let moved = |local_id: u32, from: [i32; 3]| mallet_core::moves::ObjectMove {
        object: mallet_core::ObjectRef {
            plugin: reference.plugin.clone(),
            local_id,
        },
        cell: None,
        from,
        offset: [975, 420, 0],
        turn: 0,
        teleport: None,
        restore: None,
    };
    let mut moves: Vec<_> = reference
        .boat
        .clone()
        .map(|id| moved(id, reference.boat_at))
        .collect();
    moves.push(moved(reference.deck, reference.deck_at));
    moves
}

/// What the harbour's moves left behind, and what the ways do with and
/// without them. `cargo test -p mallet-engine --release --test harbour_probe
/// the_left_behind -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_left_behind() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let reference = Reference::read();
    let moves = harbour_moves(&reference);
    let at = std::time::Instant::now();
    let along = mallet_engine::carried_moves(&options, "Tamriel", &moves);
    println!(
        "== left behind by the {} moves: {} things ({} ms)",
        moves.len(),
        along.len(),
        at.elapsed().as_millis()
    );
    for each in &along {
        println!(
            "  {}|{} from {:?} by {:?} turn {}",
            each.object.plugin, each.object.local_id, each.from, each.offset, each.turn
        );
    }
    let centre = reference.stood();
    let count = |routes: &mallet_core::routes::AreaRoutes| {
        let of = |state| {
            routes
                .routes
                .iter()
                .filter(|route| route.state == state)
                .count()
        };
        format!(
            "{} stops, {} ways: {} same, {} longer, {} broken, {} new",
            routes.stops.len(),
            routes.routes.len(),
            of(mallet_core::routes::RouteState::Same),
            of(mallet_core::routes::RouteState::Longer),
            of(mallet_core::routes::RouteState::Broken),
            of(mallet_core::routes::RouteState::New),
        )
    };
    let plain = mallet_engine::area_routes(
        &options,
        "Tamriel",
        Some(centre),
        4096.0,
        (&[], &[]),
        (&[], &[]),
    )
    .unwrap();
    println!("== ways as the game has them: {}", count(&plain));
    let at = std::time::Instant::now();
    let carried = mallet_engine::area_routes(
        &options,
        "Tamriel",
        Some(centre),
        4096.0,
        (&[], &[]),
        (&moves, &[]),
    )
    .unwrap();
    println!(
        "== ways with the moves, paths carried along: {} ({} ms)",
        count(&carried),
        at.elapsed().as_millis()
    );
    let moved_stops = plain
        .stops
        .iter()
        .zip(&carried.stops)
        .filter(|(before, after)| before.position != after.position)
        .count();
    println!("  stops that stand elsewhere: {moved_stops}");
    let relay = mallet_core::path_build::PathBuild {
        location: harbour(),
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(mallet_core::path_build::PathRelay {
            within: Some([
                reference.boat_at[0] - 805,
                reference.boat_at[1] - 669,
                reference.boat_at[0] + 1_001,
                reference.boat_at[1] + 834,
            ]),
            ..mallet_core::path_build::PathRelay::default()
        }),
    };
    let at = std::time::Instant::now();
    let relaid = mallet_engine::area_routes(
        &options,
        "Tamriel",
        Some(centre),
        4096.0,
        (&[], &[]),
        (&moves, std::slice::from_ref(&relay)),
    )
    .unwrap();
    println!(
        "== ways with the moves and the region laid anew: {} ({} ms)",
        count(&relaid),
        at.elapsed().as_millis()
    );
    // What the patch writes for the place, with the user's own region and cut.
    let check = mallet_engine::world_check(&options, &harbour(), &[]).unwrap();
    let dissolve = WorldChoice {
        location: harbour(),
        fingerprint: check.fingerprint,
        steps: vec![WorldStep::Dissolve],
    };
    let root = tempfile::tempdir().unwrap();
    let patch = mallet_core::Patch {
        name: "Harbour Probe".to_owned(),
        moves: Some(mallet_core::moves::Moves {
            moves: moves.clone(),
        }),
        repairs: Some(PathRepairs {
            builds: vec![relay],
            world: vec![dissolve],
            ..PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    println!(
        "== the patch with the moves, the region and the cut: {} objects moved, {} meshes written",
        created.moved, created.repaired
    );
    for proof in &created.repair_proofs {
        println!(
            "  proof {:?} {}: {} meshes, {} written, as planned {}, lost {}",
            proof.kind,
            proof.key,
            proof.meshes,
            proof.written,
            proof.as_planned,
            proof.lost.len()
        );
    }
    let around = mallet_engine::world_buried_around(&options, &harbour());
    for check in &around {
        println!(
            "== beside the harbour {:?}: {} to cut",
            check.location,
            check
                .buried
                .iter()
                .map(|count| count.dissolved)
                .sum::<u32>()
        );
    }
}

/// The move decisions of the active patch as the settings file keeps them
/// (`MALLET_SETTINGS`, or the usual place): read as text, nothing is
/// written. Outside moves first, then how many lie in interiors.
fn stored_moves() -> (Vec<mallet_core::moves::ObjectMove>, usize) {
    let path = std::env::var_os("MALLET_SETTINGS")
        .map(std::path::PathBuf::from)
        .or_else(mallet_engine::default_settings_path)
        .unwrap();
    let settings: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let book = &settings["games"]["skyrimse"]["patchBook"];
    let active = book["active"].as_str().unwrap();
    let patch = book["patches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|patch| patch["id"].as_str() == Some(active))
        .unwrap();
    println!(
        "settings: {} (patch {:?})",
        path.display(),
        patch["name"].as_str().unwrap_or("?")
    );
    let mut outside = Vec::new();
    let mut inside = 0;
    for (key, value) in patch["decisions"].as_object().unwrap() {
        let Some(rest) = key.strip_prefix("move:") else {
            continue;
        };
        let Some((plugin, local_id)) = rest.rsplit_once('|') else {
            continue;
        };
        let Some(kept) = value
            .as_str()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        else {
            continue;
        };
        let whole = |field: &serde_json::Value| field.as_f64().unwrap_or(0.0).round() as i32;
        let offset = [whole(&kept["dx"]), whole(&kept["dy"]), whole(&kept["dz"])];
        let turn = whole(&kept["rz"]);
        if offset == [0, 0, 0] && turn % 360 == 0 {
            continue;
        }
        if kept["cell"].is_string() {
            inside += 1;
            continue;
        }
        outside.push(mallet_core::moves::ObjectMove {
            object: mallet_core::ObjectRef {
                plugin: plugin.to_owned(),
                local_id: local_id.parse().unwrap(),
            },
            cell: None,
            from: [
                whole(&kept["at"][0]),
                whole(&kept["at"][1]),
                whole(&kept["at"][2]),
            ],
            offset,
            turn,
            teleport: None,
            restore: None,
        });
    }
    (outside, inside)
}

/// What today's code does with the moves an old version stored (the user's
/// patch was decided around 0.4.0, long before a move took along what
/// stands on it): what the engine finds left behind, world by world, and
/// what a patch written from the stored moves alone moves. Reads the
/// settings file and the setup; the patch goes into a temporary folder.
/// `cargo test -p mallet-engine --release --test harbour_probe
/// the_stored_moves -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_stored_moves() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let (moves, inside) = stored_moves();
    let mut by_plugin: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for each in &moves {
        *by_plugin.entry(each.object.plugin.clone()).or_default() += 1;
    }
    println!(
        "stored moves: {} outside {:?}, {} in interiors",
        moves.len(),
        by_plugin,
        inside
    );
    let mut along_all = 0;
    for world in ["Tamriel", "Falskaar", "DLC2SolstheimWorld"] {
        let at = std::time::Instant::now();
        let along = mallet_engine::carried_moves(&options, world, &moves);
        println!(
            "== {world}: {} things stand on moved objects and have no move stored ({} ms)",
            along.len(),
            at.elapsed().as_millis()
        );
        along_all += along.len();
        for each in &along {
            println!(
                "  {}|{} from {:?} by {:?} turn {}",
                each.object.plugin, each.object.local_id, each.from, each.offset, each.turn
            );
        }
    }
    let root = tempfile::tempdir().unwrap();
    let patch = mallet_core::Patch {
        name: "Stored Moves Probe".to_owned(),
        moves: Some(mallet_core::moves::Moves {
            moves: moves.clone(),
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let at = std::time::Instant::now();
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    println!(
        "== a patch written from the {} stored moves alone moves {} objects ({} found left behind; {} ms)",
        moves.len(),
        created.moved,
        along_all,
        at.elapsed().as_millis()
    );
}

/// A move made today: the longboat's eight parts picked, moved by a new
/// offset and turned, with nothing else recorded (as if the window had
/// recorded no companion at all): what goes along, where the places of the
/// ways then stand, and what the patch written from those moves moves.
/// `cargo test -p mallet-engine --release --test harbour_probe
/// a_move_made_today -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn a_move_made_today() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let reference = Reference::read();
    let boat: Vec<mallet_core::ObjectRef> = reference
        .boat
        .clone()
        .map(|local_id| mallet_core::ObjectRef {
            plugin: reference.plugin.clone(),
            local_id,
        })
        .collect();
    let today: Vec<mallet_core::moves::ObjectMove> = boat
        .iter()
        .map(|object| mallet_core::moves::ObjectMove {
            object: object.clone(),
            cell: None,
            from: reference.boat_at,
            offset: [-300, -650, 0],
            turn: 20,
            teleport: None,
            restore: None,
        })
        .collect();
    let along = mallet_engine::carried_moves(&options, "Tamriel", &today);
    println!(
        "== the boat's 8 parts moved today by [-300, -650, 0] and 20 degrees: {} things go along",
        along.len()
    );
    for each in &along {
        println!(
            "  {}|{} from {:?} by {:?} turn {}",
            each.object.plugin, each.object.local_id, each.from, each.offset, each.turn
        );
    }
    let centre = reference.stood();
    let count = |routes: &mallet_core::routes::AreaRoutes| {
        let of = |state| {
            routes
                .routes
                .iter()
                .filter(|route| route.state == state)
                .count()
        };
        format!(
            "{} ways: {} same, {} longer, {} broken, {} new",
            routes.routes.len(),
            of(mallet_core::routes::RouteState::Same),
            of(mallet_core::routes::RouteState::Longer),
            of(mallet_core::routes::RouteState::Broken),
            of(mallet_core::routes::RouteState::New),
        )
    };
    let plain = mallet_engine::area_routes(
        &options,
        "Tamriel",
        Some(centre),
        4096.0,
        (&[], &[]),
        (&[], &[]),
    )
    .unwrap();
    let moved = mallet_engine::area_routes(
        &options,
        "Tamriel",
        Some(centre),
        4096.0,
        (&[], &[]),
        (&today, &[]),
    )
    .unwrap();
    let elsewhere: Vec<String> = plain
        .stops
        .iter()
        .zip(&moved.stops)
        .filter(|(before, after)| before.position != after.position)
        .map(|(before, after)| {
            format!(
                "{}|{} {:?} -> {:?}",
                before.object.plugin, before.object.local_id, before.position, after.position
            )
        })
        .collect();
    println!("== ways before: {}", count(&plain));
    println!("== ways with today's move: {}", count(&moved));
    println!("  places of the ways that stand elsewhere: {elsewhere:?}");
    let root = tempfile::tempdir().unwrap();
    let patch = mallet_core::Patch {
        name: "Today Probe".to_owned(),
        moves: Some(mallet_core::moves::Moves {
            moves: today.clone(),
        }),
        ..mallet_core::Patch::default()
    };
    let manager = mallet_engine::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..mallet_engine::ManagerOptions::default()
    };
    let created = mallet_engine::create_patch(&patch, &manager).unwrap();
    println!(
        "== the patch written from today's 8 moves moves {} objects",
        created.moved
    );
}
