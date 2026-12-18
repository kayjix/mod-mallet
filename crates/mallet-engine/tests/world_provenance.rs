//! A probe of the real setup, read only ("Mallet your world", milestone 1):
//! who placed what, whose paths serve it and what the override is for at
//! Riften Stables (Tamriel 42,-23) and at the places where two plugins' paths
//! lie over each other, then what the place offers (buried triangles, the
//! graft). Nothing is written. Run with
//! `cargo test -p mallet-engine --release --test world_provenance -- --ignored --nocapture`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::print_stdout)]

use mallet_core::paths_between::PathLocation;
use mallet_core::paths_world::{PlaceProvenance, ServedPlace};

fn names(list: &[ServedPlace]) -> String {
    let shown: Vec<String> = list
        .iter()
        .take(6)
        .map(|place| {
            format!(
                "{:?} {} (placed by {}, game uses {})",
                place.kind,
                place.name.as_deref().unwrap_or("?"),
                place.placed_by,
                place.moved_by
            )
        })
        .collect();
    format!("{} [{}]", list.len(), shown.join("; "))
}

fn print(provenance: &PlaceProvenance) {
    println!("case: {:?}", provenance.case);
    let placers: Vec<String> = provenance
        .placed
        .iter()
        .take(6)
        .map(|each| format!("{} {}", each.plugin, each.count))
        .collect();
    println!("  placed by: {}", placers.join(", "));
    for mesh in &provenance.meshes {
        println!(
            "  mesh {} winner {} base {:?} class {:?}",
            mesh.navmesh, mesh.winner, mesh.base, mesh.class
        );
        println!("    change {:?}", mesh.change);
        println!(
            "    S_Y (served only by the winner): {}",
            names(&mesh.winner_serves)
        );
        for loser in &mesh.losers {
            println!("    S_X ({}): {}", loser.plugin, names(&loser.serves));
        }
    }
    for stack in &provenance.stacks {
        println!(
            "  stack {} over {} (game {}): first serves {}, second serves {}, redundant {}",
            stack.first,
            stack.second,
            stack.game,
            names(&stack.first_serves),
            names(&stack.second_serves),
            stack.redundant
        );
    }
}

#[test]
#[ignore = "reads the real setup"]
fn riften_stables_and_the_stacked_places() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let started = std::time::Instant::now();
    let report = mallet_engine::scan(&options).unwrap();
    println!(
        "scan: {} s, {} stacked places, {} meshes between mods",
        started.elapsed().as_secs(),
        report.path_stacks.len(),
        report.path_conflicts.len()
    );

    let riften = PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 42,
        y: -23,
    };
    println!("\n== Riften Stables, Tamriel 42,-23");
    for conflict in report
        .path_conflicts
        .iter()
        .filter(|each| each.location == riften)
    {
        println!(
            "scan: mesh {} winner {} losers {:?} state {:?}",
            conflict.navmesh, conflict.winner, conflict.losers, conflict.state
        );
    }
    for stack in report
        .path_stacks
        .iter()
        .filter(|each| each.location == riften)
    {
        println!(
            "scan: stack {} over {} ({} m2) meshes {:?}",
            stack.first, stack.second, stack.square_metres, stack.navmeshes
        );
    }
    let at = std::time::Instant::now();
    let check = mallet_engine::world_check(&options, &riften, &report.path_stacks).unwrap();
    print(&check.provenance);
    for count in &check.buried {
        println!("  buried {count:?}");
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
    println!("  {} ms", at.elapsed().as_millis());

    println!("\n== the stacked places");
    for stack in &report.path_stacks {
        println!(
            "\n{} | {} over {} | {} m2",
            stack.place, stack.first, stack.second, stack.square_metres
        );
        let at = std::time::Instant::now();
        let provenance =
            mallet_engine::world_provenance(&options, &stack.location, std::slice::from_ref(stack))
                .unwrap();
        print(&provenance);
        println!("  {} ms", at.elapsed().as_millis());
    }
}

/// Riften Stables with the existing check of ADR 0093 and 0114 beside the
/// strict one of "Mallet your world", without a scan: `cargo test -p
/// mallet-engine --release --test world_provenance riften_plain -- --ignored
/// --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn riften_plain_and_strict_graft() {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default()).unwrap();
    let options = mallet_engine::ScanOptions {
        game_dir: Some(game_dir),
        ..mallet_engine::ScanOptions::default()
    };
    let riften = PathLocation::Exterior {
        world: "Tamriel".to_owned(),
        x: 42,
        y: -23,
    };
    let at = std::time::Instant::now();
    let plain = mallet_engine::path_fix(&options, "skyrim.esm:0E0BCB", &riften).unwrap();
    println!("plain: fix {:?}", plain.fix);
    println!(
        "  added {} removed {} restores {} still lost {} ({} ms)",
        plain.added.len(),
        plain.removed.len(),
        plain.restores.len(),
        plain.still_lost.len(),
        at.elapsed().as_millis()
    );
    let check = mallet_engine::world_check(&options, &riften, &[]).unwrap();
    for graft in &check.grafts {
        println!("strict: {:?}", graft.fix);
    }
}
