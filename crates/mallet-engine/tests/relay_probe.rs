//! A probe of the real setup, read only (package 2C): lays the paths of every
//! stacked place anew in memory and prints what the check says, tier
//! included. Nothing is written. Run with `cargo test -p mallet-engine
//! --release --test relay_probe -- --ignored --nocapture`.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::cast_possible_truncation
)]

use mallet_core::path_build::{PathBuild, PathRelay};

#[test]
#[ignore = "reads the real setup"]
fn stacked_places_laid_anew() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let started = std::time::Instant::now();
    let report = mallet_engine::scan(&options).unwrap();
    println!(
        "scan: {} s, {} stacked places",
        started.elapsed().as_secs(),
        report.path_stacks.len()
    );
    for stack in &report.path_stacks {
        let mut points: Vec<[i32; 2]> = Vec::new();
        for corners in stack.first_triangles.iter().chain(&stack.second_triangles) {
            points.extend(corners.iter().map(|corner| [corner[0], corner[1]]));
        }
        let west = points.iter().map(|point| point[0]).min().unwrap() - 512;
        let south = points.iter().map(|point| point[1]).min().unwrap() - 512;
        let east = points.iter().map(|point| point[0]).max().unwrap() + 512;
        let north = points.iter().map(|point| point[1]).max().unwrap() + 512;
        let build = PathBuild {
            location: stack.location.clone(),
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some([west, south, east, north]),
            }),
        };
        let at = std::time::Instant::now();
        let check = mallet_engine::path_build(&options, &build);
        let quality = check.quality.as_ref().map_or_else(
            || "none".to_owned(),
            |quality| {
                format!(
                    "{:?} coverage {} clearance {} reached {}/{} lost {}",
                    quality.tier,
                    quality.coverage,
                    quality.clearance,
                    quality.reached,
                    quality.of,
                    quality.lost
                )
            },
        );
        println!(
            "{} | {} / {} | {} m2 | box {}x{} at {},{} | refusal {:?} | taken out {} laid {} ({} m2) joined {} meshes {} | {} | reached again {:?} lost {:?} | {} ms",
            stack.place,
            stack.first,
            stack.second,
            stack.square_metres,
            east - west,
            north - south,
            west,
            south,
            check.refusal,
            check.taken_out,
            check.laid,
            check.laid_square_metres,
            check.joined,
            check.navmeshes.len(),
            quality,
            check.reached,
            check.lost,
            at.elapsed().as_millis()
        );
    }
}

/// Rift Retreat (Tamriel 19,-18), read only: lays the cell's paths anew in
/// memory and prints the proposal: tier, reach, and how many of the triangles
/// taken out lay inside a building (the tower itself is singled out by the probe in `path_relay.rs`). Run with `cargo test -p mallet-engine
/// --release --test relay_probe rift_retreat -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn rift_retreat_laid_anew() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let location = mallet_core::paths_between::PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 19,
        y: -18,
    };
    // The middle of the cell: the margin of a proposal makes the box.
    let (x, y) = (19 * 4096 + 2048, -18 * 4096 + 2048);
    for spread in [512, 1024, 1536] {
        let places = [
            [x - spread + 512, y - spread + 512],
            [x + spread - 512, y + spread - 512],
        ];
        let at = std::time::Instant::now();
        let Some(proposal) =
            mallet_engine::relay_proposal(&options, location.clone(), &places, &[])
        else {
            println!("no proposal");
            continue;
        };
        let check = &proposal.check;
        println!(
            "box +-{spread}: tier {:?} offer first {} | refusal {:?} | taken out {} (inside buildings {}) laid {} ({} m2) joined {} | quality {:?} | reached again {:?} lost {:?} | {} ms",
            proposal.tier,
            proposal.offer_first,
            check.refusal,
            check.taken_out,
            check.inside_buildings,
            check.laid,
            check.laid_square_metres,
            check.joined,
            check.quality,
            check.reached,
            check.lost,
            at.elapsed().as_millis()
        );
    }
}

/// One cell of the real setup, read only: lays the paths of the box of
/// `half` units round the middle of cell `PROBE_CELL` ("x,y", in Tamriel;
/// `PROBE_HALF` units, 768 by default) anew in memory and prints the check,
/// so that one stacked place can be looked at without the scan of all.
#[test]
#[ignore = "reads the real setup"]
fn one_place_laid_anew() {
    let Ok(cell) = std::env::var("PROBE_CELL") else {
        return;
    };
    let half: i32 = std::env::var("PROBE_HALF")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(768);
    let at: Option<(i32, i32)> = std::env::var("PROBE_AT").ok().and_then(|value| {
        let (a, b) = value.split_once(',')?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    });
    let (x, y) = cell.split_once(',').unwrap();
    let (x, y): (i32, i32) = (x.trim().parse().unwrap(), y.trim().parse().unwrap());
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let (middle_x, middle_y) = at.unwrap_or((x * 4096 + 2048, y * 4096 + 2048));
    let build = PathBuild {
        location: mallet_core::paths_between::PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x,
            y,
        },
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(PathRelay {
            hidden: Vec::new(),
            moves: Vec::new(),
            within: Some([
                middle_x - half,
                middle_y - half,
                middle_x + half,
                middle_y + half,
            ]),
        }),
    };
    let check = mallet_engine::path_build(&options, &build);
    println!(
        "{cell} half {half}: refusal {:?} taken out {} laid {} joined {} quality {:?} lost {:?}",
        check.refusal, check.taken_out, check.laid, check.joined, check.quality, check.lost
    );
}

/// The harbour of Solitude (Tamriel -16,22), read only: lays the paths of
/// the region around the ships anew in memory, as they stand and with the
/// whole group of ships moved 10 m (700 units) to the east and to the
/// north, and prints what the check says: the numbers the paths book keeps
/// under *Solitude harbour*. Run with `cargo test -p mallet-engine --release
/// --test relay_probe harbour -- --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn harbour_laid_anew() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let centre = [-63_488.0_f32, 92_160.0_f32];
    let parts = mallet_engine::ship_parts(&options, "Tamriel", centre).unwrap();
    println!("ship parts: {}", parts.len());
    let objects: Vec<_> = parts.iter().map(|(object, _)| object.clone()).collect();
    for (label, offset) in [
        ("as they stand", [0, 0, 0]),
        ("10 m east", [700, 0, 0]),
        ("10 m north", [0, 700, 0]),
    ] {
        let moves: Vec<_> = parts
            .iter()
            .map(|(object, at)| mallet_core::moves::ObjectMove {
                object: object.clone(),
                cell: None,
                from: *at,
                offset,
                turn: 0,
                teleport: None,
                restore: None,
            })
            .collect();
        for half in [1536, 3072] {
            let build = PathBuild {
                location: mallet_core::paths_between::PathLocation::Exterior {
                    world: "Tamriel".to_owned(),
                    x: -16,
                    y: 22,
                },
                plugin: String::new(),
                objects: objects.clone(),
                relay: Some(PathRelay {
                    hidden: Vec::new(),
                    moves: if offset == [0, 0, 0] {
                        Vec::new()
                    } else {
                        moves.clone()
                    },
                    within: Some([
                        centre[0] as i32 - half,
                        centre[1] as i32 - half,
                        centre[0] as i32 + half,
                        centre[1] as i32 + half,
                    ]),
                }),
            };
            let at = std::time::Instant::now();
            let check = mallet_engine::path_build(&options, &build);
            println!(
                "{label}, box +-{half}: refusal {:?} | taken out {} (inside buildings {}) laid {} ({} m2) joined {} new meshes {} | quality {:?} | joints {:?} | reached again {} lost {} {:?} | {} ms",
                check.refusal,
                check.taken_out,
                check.inside_buildings,
                check.laid,
                check.laid_square_metres,
                check.joined,
                check.new_meshes,
                check.quality,
                check.joints,
                check.reached.len(),
                check.lost.len(),
                check.lost,
                at.elapsed().as_millis()
            );
        }
    }
}
