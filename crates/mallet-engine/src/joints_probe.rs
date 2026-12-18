//! A read-only probe of the real setup for the joints that meet at a corner
//! only (`mallet_analysis::navmesh_repair::Joints`). Nothing is written. Run
//! with `cargo test -p mallet-engine --release --lib joints_probe --
//! --ignored --nocapture`; `PROBE_CELL=8,-3` picks one cell of Tamriel,
//! `PROBE_HALF` (default 2048) the half side of the box laid anew.

#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::too_many_lines
)]

use std::collections::BTreeSet;

use mallet_analysis::navmesh_repair::count_joints;
use mallet_core::path_build::{PathBuild, PathRelay};
use mallet_core::paths_between::PathLocation;

use crate::ScanOptions;

fn options() -> ScanOptions {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    ScanOptions {
        game_dir: Some(game_dir),
        ..ScanOptions::default()
    }
}

/// Lays the box anew and prints the joints before and after.
fn report(options: &ScanOptions, place: &str, location: &PathLocation, within: [i32; 4]) {
    let build = PathBuild {
        location: location.clone(),
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(PathRelay {
            hidden: Vec::new(),
            moves: Vec::new(),
            within: Some(within),
        }),
    };
    let at = std::time::Instant::now();
    let Ok(made) = crate::path_relay::made(options, &build, &[], &[]) else {
        println!("{place}: refused");
        return;
    };
    let check = crate::path_build::describe(&build, &made);
    // Every corner of the changed meshes where fans meet at the corner only,
    // whichever triangles they are, against the same meshes before.
    let (mut whole, mut before) = (0u32, 0u32);
    for repaired in &made.built.repair.navmeshes {
        whole += count_joints(&repaired.after, &repaired.removed, None);
        if let Some(old) = made.near.navmeshes.get(repaired.navmesh) {
            before += count_joints(old, &BTreeSet::new(), None);
        }
    }
    let created: u32 = made
        .built
        .created
        .iter()
        .map(|mesh| count_joints(&mesh.shape, &BTreeSet::new(), None))
        .sum();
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
    let joints = made.built.joints;
    println!(
        "{place} | laid {} | joints with new paths: found {} joined {} left {} | all corner-only joints in the changed meshes: before the change {before}, now {whole}, new meshes {created} | {quality} | refusal {:?} | {} ms",
        check.laid,
        joints.found,
        joints.triangles,
        joints.left,
        check.refusal,
        at.elapsed().as_millis()
    );
}

#[test]
#[ignore = "reads the real setup"]
fn stacked_places() {
    let options = options();
    let report_of_scan = crate::scan(&options).unwrap();
    for stack in &report_of_scan.path_stacks {
        let mut points: Vec<[i32; 2]> = Vec::new();
        for corners in stack.first_triangles.iter().chain(&stack.second_triangles) {
            points.extend(corners.iter().map(|corner| [corner[0], corner[1]]));
        }
        let west = points.iter().map(|point| point[0]).min().unwrap() - 512;
        let south = points.iter().map(|point| point[1]).min().unwrap() - 512;
        let east = points.iter().map(|point| point[0]).max().unwrap() + 512;
        let north = points.iter().map(|point| point[1]).max().unwrap() + 512;
        report(
            &options,
            &stack.place,
            &stack.location,
            [west, south, east, north],
        );
    }
}

#[test]
#[ignore = "reads the real setup"]
fn one_cell() {
    let Ok(cell) = std::env::var("PROBE_CELL") else {
        return;
    };
    let half: i32 = std::env::var("PROBE_HALF")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2048);
    let (x, y) = cell.split_once(',').unwrap();
    let (x, y): (i32, i32) = (x.trim().parse().unwrap(), y.trim().parse().unwrap());
    let (middle_x, middle_y) = (x * 4096 + 2048, y * 4096 + 2048);
    report(
        &options(),
        &format!("Tamriel {cell}"),
        &PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x,
            y,
        },
        [
            middle_x - half,
            middle_y - half,
            middle_x + half,
            middle_y + half,
        ],
    );
}
