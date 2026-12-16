//! A probe of the real setup, read only (package 2C): lays the paths of every
//! stacked place anew in memory and prints what the check says, tier
//! included. Nothing is written. Run with `cargo test -p mallet-engine
//! --release --test relay_probe -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::print_stdout)]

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
            "{} | {} / {} | {} m2 | box {}x{} | refusal {:?} | taken out {} laid {} ({} m2) joined {} meshes {} | {} | reached again {:?} lost {:?} | {} ms",
            stack.place,
            stack.first,
            stack.second,
            stack.square_metres,
            east - west,
            north - south,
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
