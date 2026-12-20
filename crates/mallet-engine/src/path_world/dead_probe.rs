//! Probes of the real setup, read only, for whole dead parts across cell
//! borders. Ignored: they read this machine's game.
//!
//! ```text
//! DEAD_CELLS="-16,22;-17,22;-17,23;-16,23" cargo test -p mallet-engine --release --lib dead_parts -- --ignored --nocapture
//! ```

#![allow(
    clippy::print_stdout,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::pedantic,
    clippy::too_many_lines
)]

use std::collections::{BTreeMap, BTreeSet};

use mallet_analysis::navmesh_audit::anchors_of_placed;
use mallet_analysis::paths_buried::parts::{PartMesh, dead_parts};
use mallet_analysis::paths_buried::{self, Buried, Protection, floating};
use mallet_core::facts::navmeshes::{Beyond, GroundCell};
use mallet_core::paths_between::PathLocation;

use super::{Read, WINDOW, judge, protection_points, read_place_wide, with_objects};
use crate::ScanOptions;

fn options() -> Option<ScanOptions> {
    mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default())?;
    crate::default_settings_path()
        .and_then(|path| crate::load_settings(&path).ok())
        .map(|settings| settings.scan_options())
}

fn cells_asked() -> Vec<(i32, i32)> {
    std::env::var("DEAD_CELLS")
        .unwrap_or_else(|_| "-16,22".to_owned())
        .split(';')
        .filter_map(|cell| {
            let (x, y) = cell.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}

/// The height of the land and the water at `x`, `y`.
fn land_at(ground: &[GroundCell], x: f64, y: f64) -> Option<(f64, Option<f64>)> {
    let (cx, cy) = ((x / 4096.0).floor(), (y / 4096.0).floor());
    let cell = ground
        .iter()
        .find(|cell| f64::from(cell.x) == cx && f64::from(cell.y) == cy)?;
    let (fx, fy) = ((x - cx * 4096.0) / 128.0, (y - cy * 4096.0) / 128.0);
    let (ix, iy) = ((fx.floor() as usize).min(31), (fy.floor() as usize).min(31));
    let (tx, ty) = (fx - ix as f64, fy - iy as f64);
    let point = |px: usize, py: usize| cell.heights.get(py * 33 + px).copied().map(f64::from);
    let south = point(ix, iy)? * (1.0 - tx) + point(ix + 1, iy)? * tx;
    let north = point(ix, iy + 1)? * (1.0 - tx) + point(ix + 1, iy + 1)? * tx;
    Some((south * (1.0 - ty) + north * ty, cell.water.map(f64::from)))
}

#[test]
#[ignore = "reads the real setup"]
fn dead_parts_at_cells() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== Tamriel {x},{y}");
        let started = std::time::Instant::now();
        let narrow = super::read_place(&options, &location).unwrap();
        let narrow_judged = super::judge_in(&options, &narrow, false);
        println!(
            "narrow: {:?} waiting {} in {:?}",
            narrow_judged
                .judged
                .meshes
                .iter()
                .map(|(count, _, taken)| (
                    count.navmesh.as_str(),
                    count.triangles,
                    count.buried,
                    count.protected,
                    count.dissolved,
                    taken.len()
                ))
                .collect::<Vec<_>>(),
            narrow_judged.waiting,
            started.elapsed()
        );
        let started = std::time::Instant::now();
        let (read, judged) = judge(&options, &location).unwrap();
        println!(
            "judged (window read {} meshes) in {:?}:",
            read.near.navmeshes.len(),
            started.elapsed()
        );
        for (count, id, taken) in &judged.meshes {
            println!(
                "  {id} tri {} buried {} carried {} protected {} (by {:?}) needed {} dissolved {} taken {}",
                count.triangles,
                count.buried,
                count.carried,
                count.protected,
                count.protected_by,
                count.needed,
                count.dissolved,
                taken.len()
            );
        }
        println!(
            "  dead parts triangles: {}",
            judged.dead.values().map(BTreeSet::len).sum::<usize>()
        );
        census(&options, &location);
    }
}

/// The components of all the paths in the window around `location`, and what
/// is left of those that hold triangles to cut.
fn census(options: &ScanOptions, location: &PathLocation) {
    let read: Read = read_place_wide(options, location, WINDOW).unwrap();
    let points = protection_points(&read.destinations);
    let own = read.cell_meshes();
    let mut founds: Vec<(usize, Buried)> = Vec::new();
    for (index, shape) in read.near.navmeshes.iter().enumerate() {
        if !shape.used {
            continue;
        }
        let anchors = anchors_of_placed(&read.anchors, &shape.place);
        let protection = Protection {
            points: &points,
            anchors: &anchors,
        };
        let mut found = paths_buried::buried(&read.near, index, &[], &protection);
        if found.buried > 0 {
            found = with_objects(options, &read, index, &found, &protection)
                .unwrap_or_else(|| found.held_back());
        }
        // As the check does: a net on the sea floor is never cut, nor freed
        // by a link, so the census does not count it among the dead parts.
        floating::swim_guard(&read.near, index, &mut found);
        founds.push((index, found));
    }
    let list: Vec<PartMesh<'_>> = founds
        .iter()
        .map(|(index, found)| PartMesh {
            shape: &read.near.navmeshes[*index],
            buried: found,
        })
        .collect();
    let parts = dead_parts(&list);
    println!(
        "  window: {} meshes, {} triangles; dead parts {} ({} triangles, freed {})",
        list.len(),
        list.iter()
            .map(|mesh| mesh.shape.triangles.len())
            .sum::<usize>(),
        parts.parts.len(),
        parts.cut.values().map(BTreeSet::len).sum::<usize>(),
        parts.freed.values().map(BTreeSet::len).sum::<usize>()
    );
    for (rank, part) in parts.parts.iter().take(8).enumerate() {
        println!(
            "    part {rank}: {} triangles in {:?}",
            part.size(),
            part.triangles
                .iter()
                .map(|(id, set)| format!("{id}:{}", set.len()))
                .collect::<Vec<_>>()
        );
    }
    // The components of every triangle of the window.
    let by_id: BTreeMap<_, _> = list
        .iter()
        .enumerate()
        .map(|(at, mesh)| (&mesh.shape.id, at))
        .collect();
    let mut parent: BTreeMap<(usize, u32), (usize, u32)> = BTreeMap::new();
    fn find(parent: &mut BTreeMap<(usize, u32), (usize, u32)>, node: (usize, u32)) -> (usize, u32) {
        let mut root = node;
        while let Some(next) = parent.get(&root).copied() {
            if next == root {
                break;
            }
            root = next;
        }
        parent.insert(node, root);
        root
    }
    let mut open: BTreeSet<(usize, u32)> = BTreeSet::new();
    for (at, mesh) in list.iter().enumerate() {
        for number in 0..mesh.shape.triangles.len() {
            let number = number as u32;
            parent.insert((at, number), (at, number));
        }
    }
    for (at, mesh) in list.iter().enumerate() {
        for (number, edges) in (0u32..).zip(&mesh.shape.edges) {
            for beyond in edges {
                let other = match beyond {
                    Beyond::Triangle(other) => Some((at, *other)),
                    Beyond::Link { navmesh, triangle } => {
                        let found = by_id.get(navmesh).map(|other| (*other, *triangle));
                        if found.is_none() {
                            open.insert((at, number));
                        }
                        found
                    }
                    Beyond::Nothing => None,
                };
                if let Some(other) = other
                    && parent.contains_key(&other)
                {
                    let (a, b) = (find(&mut parent, (at, number)), find(&mut parent, other));
                    parent.insert(a, b);
                }
            }
        }
    }
    let mut cut_nodes: BTreeSet<(usize, u32)> = BTreeSet::new();
    for (at, mesh) in list.iter().enumerate() {
        if let Some(set) = parts.cut.get(&mesh.shape.id) {
            for number in set {
                cut_nodes.insert((at, *number));
            }
        }
    }
    let mut components: BTreeMap<(usize, u32), Vec<(usize, u32)>> = BTreeMap::new();
    let nodes: Vec<(usize, u32)> = parent.keys().copied().collect();
    for node in nodes {
        let root = find(&mut parent, node);
        components.entry(root).or_default().push(node);
    }
    let mut interesting: Vec<_> = components
        .values()
        .filter(|nodes| nodes.iter().any(|node| cut_nodes.contains(node)))
        .collect();
    interesting.sort_by_key(|nodes| std::cmp::Reverse(nodes.len()));
    println!("  components with something to cut: {}", interesting.len());
    for nodes in interesting.iter().take(12) {
        let cut = nodes.iter().filter(|node| cut_nodes.contains(node)).count();
        let touches_open = nodes.iter().any(|node| open.contains(node));
        let mut meshes: BTreeMap<String, usize> = BTreeMap::new();
        let mut rest: BTreeMap<String, usize> = BTreeMap::new();
        let mut depths: Vec<f64> = Vec::new();
        for node in nodes.iter() {
            let mesh = &list[node.0];
            *meshes.entry(mesh.shape.id.to_string()).or_default() += 1;
            if cut_nodes.contains(node) {
                continue;
            }
            let found = mesh.buried;
            let number = node.1;
            let why = if let Some((_, reason)) = found.refused.iter().find(|(n, _)| *n == number) {
                format!("protected {reason:?}")
            } else {
                let corners = mesh.shape.triangles[number as usize]
                    .map(|corner| mesh.shape.vertices[corner as usize].map(f64::from));
                let middle = [
                    (corners[0][0] + corners[1][0] + corners[2][0]) / 3.0,
                    (corners[0][1] + corners[1][1] + corners[2][1]) / 3.0,
                    (corners[0][2] + corners[1][2] + corners[2][2]) / 3.0,
                ];
                match land_at(&read.near.ground, middle[0], middle[1]) {
                    None => "no land".to_owned(),
                    Some((land, water)) => {
                        let depth = land - middle[2];
                        depths.push(depth);
                        let wet = water.is_some_and(|water| middle[2] < water);
                        let band = if depth > 64.0 {
                            "deep-not-cut (carried or corner)"
                        } else if depth > 0.0 {
                            "shallow (0-64)"
                        } else {
                            "above land"
                        };
                        format!("{band}{}", if wet { " wet" } else { "" })
                    }
                }
            };
            *rest.entry(why).or_default() += 1;
        }
        depths.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let depth_note = if depths.is_empty() {
            String::new()
        } else {
            format!(
                " depth of the rest min {:.0} median {:.0} max {:.0}",
                depths[0],
                depths[depths.len() / 2],
                depths[depths.len() - 1]
            )
        };
        println!(
            "    component {} triangles, cut {cut}, open {touches_open}; meshes {meshes:?}; left {rest:?}{depth_note}",
            nodes.len()
        );
    }
    let _ = own;
}

/// What lies under the cut triangles of a place and what the land there is.
#[test]
#[ignore = "reads the real setup"]
fn what_is_cut_under_the_land() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {location:?}");
        let Some((read, judged)) = judge(&options, &location) else {
            println!("not read");
            continue;
        };
        let own = read.cell_meshes();
        for cell in &read.near.ground {
            if cell.x == x && cell.y == y {
                let low = cell.heights.iter().min().copied().unwrap_or(0);
                let high = cell.heights.iter().max().copied().unwrap_or(0);
                println!(
                    "land of the cell: {low} to {high}, water {:?}, points {}",
                    cell.water,
                    cell.heights.len()
                );
            }
        }
        println!("ground cells read: {}", read.near.ground.len());
        for (count, id, taken) in &judged.meshes {
            let Some(shape) = read.near.navmeshes.iter().find(|s| s.used && s.id == *id) else {
                continue;
            };
            let mut depths = Vec::new();
            let mut zs = Vec::new();
            for number in taken {
                let Some(corners) = shape.triangles.get(*number as usize) else {
                    continue;
                };
                let c = corners.map(|corner| shape.vertices[corner as usize].map(f64::from));
                let middle = [
                    (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                    (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                    (c[0][2] + c[1][2] + c[2][2]) / 3.0,
                ];
                if let Some((land, _)) = land_at(&read.near.ground, middle[0], middle[1]) {
                    depths.push(land - middle[2]);
                }
                zs.push(middle[2]);
            }
            depths.sort_by(|a, b| a.partial_cmp(b).unwrap());
            zs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            if depths.is_empty() {
                continue;
            }
            println!(
                "{id} plugin {} tri {} buried {} protected {} (by {:?}) taken {}: depth {:.0} / {:.0} / {:.0}, z {:.0} / {:.0}",
                shape.plugin,
                count.triangles,
                count.buried,
                count.protected,
                count.protected_by,
                taken.len(),
                depths[0],
                depths[depths.len() / 2],
                depths[depths.len() - 1],
                zs[0],
                zs[zs.len() - 1]
            );
        }
        let _ = own;
    }
}

/// What the thorough style offers at some places: the region, what it takes
/// out and lays, the tier, the choice.
#[test]
#[ignore = "reads the real setup"]
fn thorough_at_cells() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {x},{y}");
        let started = std::time::Instant::now();
        let minimal = crate::world_check_in(
            &options,
            &location,
            &[],
            mallet_core::world_module::WorldStyle::Minimal,
        );
        let minimal_time = started.elapsed();
        let started = std::time::Instant::now();
        let thorough = crate::world_check_in(
            &options,
            &location,
            &[],
            mallet_core::world_module::WorldStyle::Thorough,
        );
        let thorough_time = started.elapsed();
        let Some(thorough) = thorough else {
            println!("not read");
            continue;
        };
        println!(
            "minimal steps {:?} in {:?}; thorough steps {:?} in {:?}",
            minimal
                .and_then(|check| check.choice)
                .map(|choice| choice.steps),
            minimal_time,
            thorough.choice.as_ref().map(|choice| &choice.steps),
            thorough_time
        );
        println!(
            "buried {:?}",
            thorough
                .buried
                .iter()
                .filter(|count| count.buried > 0)
                .map(|count| (
                    count.navmesh.as_str(),
                    count.buried,
                    count.dissolved,
                    count.protected,
                    count.uncertain
                ))
                .collect::<Vec<_>>()
        );
        match &thorough.relay {
            None => println!("no region: the cut leaves no dry walkable ground bare"),
            Some(proposal) => {
                let check = &proposal.check;
                println!(
                    "region {:?}: refusal {:?}, taken out {}, laid {} ({} m2), joined {}, reached {:?}, lost {:?}, tier {:?}, offer {}, inside buildings {}, meshes {}",
                    proposal.build.relay.as_ref().and_then(|relay| relay.within),
                    check.refusal,
                    check.taken_out,
                    check.laid,
                    check.laid_square_metres,
                    check.joined,
                    check.reached,
                    check.lost,
                    proposal.tier,
                    proposal.offer_first,
                    check.inside_buildings,
                    check.navmeshes.len()
                );
            }
        }
    }
}

/// A patch with the thorough choice of some places, written into a temporary
/// folder: the proofs of what is written.
#[test]
#[ignore = "reads the real setup"]
fn thorough_patch_at_cells() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let mut choices = Vec::new();
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        let Some(check) = crate::world_check_in(
            &options,
            &location,
            &[],
            mallet_core::world_module::WorldStyle::Thorough,
        ) else {
            continue;
        };
        println!(
            "{x},{y}: steps {:?}",
            check.choice.as_ref().map(|choice| &choice.steps)
        );
        choices.extend(check.choice);
    }
    let root = tempfile::tempdir().unwrap();
    let patch = mallet_core::Patch {
        name: "Thorough Probe".to_owned(),
        repairs: Some(mallet_core::walkway_repair::PathRepairs {
            world: choices,
            ..mallet_core::walkway_repair::PathRepairs::default()
        }),
        ..mallet_core::Patch::default()
    };
    let manager = crate::ManagerOptions {
        link_dir: Some(root.path().join("link")),
        setup: Some(options.clone()),
        ..crate::ManagerOptions::default()
    };
    let started = std::time::Instant::now();
    match crate::create_patch(&patch, &manager) {
        Err(error) => println!("not written: {error}"),
        Ok(created) => {
            println!(
                "written in {:?}: {} meshes repaired, clashes {:?}",
                started.elapsed(),
                created.repaired,
                created.clashes.len()
            );
            for proof in &created.repair_proofs {
                println!(
                    "  proof {:?} {}: {} meshes, {} written, as planned {}, lost {:?}",
                    proof.kind,
                    proof.key,
                    proof.meshes,
                    proof.written,
                    proof.as_planned,
                    proof.lost
                );
            }
        }
    }
    // The same patch asked for again, as a run does when it installs what it
    // wrote to read: reused, not built again.
    let again = std::time::Instant::now();
    let second = crate::create_patch(&patch, &manager);
    println!(
        "asked again: {:?}, written: {}",
        again.elapsed(),
        second.is_ok()
    );
}

/// What stands near the triangles of a place that lie under the land: which
/// objects, how high, and whether their models were read. Tells why a floor
/// people walk is not seen as carried.
#[test]
#[ignore = "reads the real setup"]
fn what_stands_at_paths_under_the_land() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {location:?}");
        let Some(read) = super::read_place(&options, &location) else {
            println!("not read");
            continue;
        };
        for id in read.cell_meshes() {
            let Some(shape) = read.near.navmeshes.iter().find(|s| s.used && s.id == id) else {
                continue;
            };
            let mut middles = Vec::new();
            for corners in &shape.triangles {
                let c = corners.map(|corner| shape.vertices[corner as usize].map(f64::from));
                let middle = [
                    (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                    (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                    (c[0][2] + c[1][2] + c[2][2]) / 3.0,
                ];
                let under = [c[0], c[1], c[2], middle].iter().all(|point| {
                    land_at(&read.near.ground, point[0], point[1])
                        .is_some_and(|(land, _)| land - point[2] > 64.0)
                });
                if under {
                    middles.push(middle);
                }
            }
            if middles.is_empty() {
                continue;
            }
            let low = middles.iter().map(|m| m[2]).fold(f64::MAX, f64::min);
            let high = middles.iter().map(|m| m[2]).fold(f64::MIN, f64::max);
            println!(
                "{id} plugin {}: {} triangles under the land, z {low:.0} to {high:.0}",
                shape.plugin,
                middles.len()
            );
            let Some(shaped) = super::shaped_objects(&options, &read, &middles) else {
                println!("  objects not read");
                continue;
            };
            println!("  objects within reach: {}", shaped.placed.len());
            let mut lines = Vec::new();
            for (object, shape) in &shaped.placed {
                let at = object.position.map(f64::from);
                let near = middles
                    .iter()
                    .map(|m| (m[0] - at[0]).hypot(m[1] - at[1]))
                    .fold(f64::MAX, f64::min);
                let model = shape.model.clone().unwrap_or_default();
                let read_model = shaped
                    .meshes
                    .get(&model.to_lowercase())
                    .or_else(|| shaped.meshes.get(&model));
                lines.push((
                    near,
                    format!(
                        "  {:>5.0} away  z {:>6}  {} [{}] model {} ({}) box {:?} kind {:?} passable {}",
                        near,
                        object.position[2],
                        object.base,
                        object.plugin,
                        model,
                        match read_model {
                            Some(mesh) => format!(
                                "read, {} tris, collision {}",
                                mesh.triangles.len(),
                                mesh.collision.as_ref().map_or(0, |c| c.triangles.len())
                            ),
                            None => "not read".to_owned(),
                        },
                        shape.bounds.is_some(),
                        shape.kind,
                        shape.passable
                    ),
                ));
            }
            lines.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            for (_, line) in lines.iter().take(40) {
                println!("{line}");
            }
        }
    }
}

/// Every version of the meshes of a place: how many of its triangles lie
/// under the land the game uses, and how deep. Tells whether a mod's version
/// of a mesh or the land above it is what changed.
#[test]
#[ignore = "reads the real setup"]
fn versions_under_the_land() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {location:?}");
        let Some(read) = super::read_place(&options, &location) else {
            println!("not read");
            continue;
        };
        for id in read.cell_meshes() {
            for shape in read.versions(&id) {
                let mut depths = Vec::new();
                let mut zs = Vec::new();
                for corners in &shape.triangles {
                    let c = corners.map(|corner| shape.vertices[corner as usize].map(f64::from));
                    let middle = [
                        (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                        (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                        (c[0][2] + c[1][2] + c[2][2]) / 3.0,
                    ];
                    let under: Vec<f64> = [c[0], c[1], c[2], middle]
                        .iter()
                        .filter_map(|point| {
                            land_at(&read.near.ground, point[0], point[1])
                                .map(|(land, _)| land - point[2])
                        })
                        .collect();
                    if under.len() == 4 && under.iter().all(|depth| *depth > 64.0) {
                        depths.push(under[3]);
                        zs.push(middle);
                    }
                }
                depths.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!(
                    "{id} version of {} (used {}): {} triangles, {} under the land{}",
                    shape.plugin,
                    shape.used,
                    shape.triangles.len(),
                    depths.len(),
                    if depths.is_empty() {
                        String::new()
                    } else {
                        format!(
                            ", depth {:.0} / {:.0} / {:.0}",
                            depths[0],
                            depths[depths.len() / 2],
                            depths[depths.len() - 1]
                        )
                    }
                );
                for middle in zs.iter().take(6) {
                    println!(
                        "    at {:.0}, {:.0}, {:.0}; land {:.0}",
                        middle[0],
                        middle[1],
                        middle[2],
                        land_at(&read.near.ground, middle[0], middle[1]).map_or(0.0, |l| l.0)
                    );
                }
            }
        }
    }
}

/// The triangles of a place that lie under the land, by how deep, and how
/// many of each band have dry walkable land above them that no other path
/// covers: paths that still serve the ground above them.
#[test]
#[ignore = "reads the real setup"]
fn depth_bands_under_the_land() {
    use mallet_analysis::paths_buried::bare::bare_ground;
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {location:?}");
        let Some(read) = super::read_place(&options, &location) else {
            println!("not read");
            continue;
        };
        for id in read.cell_meshes() {
            let Some(shape) = read.near.navmeshes.iter().find(|s| s.used && s.id == id) else {
                continue;
            };
            // number -> (least depth, middle)
            let mut under: BTreeMap<u32, (f64, [f64; 3])> = BTreeMap::new();
            for (number, corners) in (0u32..).zip(&shape.triangles) {
                let c = corners.map(|corner| shape.vertices[corner as usize].map(f64::from));
                let middle = [
                    (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                    (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                    (c[0][2] + c[1][2] + c[2][2]) / 3.0,
                ];
                let depths: Vec<f64> = [c[0], c[1], c[2], middle]
                    .iter()
                    .filter_map(|point| {
                        land_at(&read.near.ground, point[0], point[1])
                            .map(|(land, _)| land - point[2])
                    })
                    .collect();
                if depths.len() == 4 && depths.iter().all(|depth| *depth > 64.0) {
                    let least = depths.iter().copied().fold(f64::MAX, f64::min);
                    under.insert(number, (least, middle));
                }
            }
            if under.is_empty() {
                continue;
            }
            let cut: BTreeMap<_, BTreeSet<u32>> =
                BTreeMap::from([(id.clone(), under.keys().copied().collect())]);
            let bare = bare_ground(&read.near, &cut);
            let is_bare = |middle: &[f64; 3]| {
                bare.iter().any(|point| {
                    (point[0] - middle[0]).abs() < 0.01 && (point[1] - middle[1]).abs() < 0.01
                })
            };
            println!("{id} ({}): {} under the land", shape.plugin, under.len());
            for (from, to) in [
                (64.0, 128.0),
                (128.0, 256.0),
                (256.0, 512.0),
                (512.0, 1024.0),
                (1024.0, f64::MAX),
            ] {
                let band: Vec<&(f64, [f64; 3])> = under
                    .values()
                    .filter(|(depth, _)| *depth > from && *depth <= to)
                    .collect();
                if band.is_empty() {
                    continue;
                }
                let serving = band.iter().filter(|(_, middle)| is_bare(middle)).count();
                println!(
                    "    least depth {from:>5.0} to {:>6}: {:>4} triangles, {:>4} with bare walkable land above",
                    if to == f64::MAX {
                        "more".to_owned()
                    } else {
                        format!("{to:.0}")
                    },
                    band.len(),
                    serving
                );
            }
        }
    }
}

/// Why each triangle a place would cut is not taken to serve the ground above
/// it: far under it, the land above under water or too steep, or which other
/// path lies on that land.
#[test]
#[ignore = "reads the real setup"]
fn why_cut_triangles_serve_no_ground() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (x, y) in cells_asked() {
        let location = PathLocation::Exterior {
            world: std::env::var("DEAD_WORLD").unwrap_or_else(|_| "Tamriel".to_owned()),
            x,
            y,
        };
        println!("\n===== {location:?}");
        let Some((read, judged)) = judge(&options, &location) else {
            println!("not read");
            continue;
        };
        for (count, id, taken) in &judged.meshes {
            println!(
                "{id}: {} triangles, buried {}, carried {}, protected {} {:?}, not judged {}, cut {}",
                count.triangles,
                count.buried,
                count.carried,
                count.protected,
                count.protected_by,
                count.uncertain,
                taken.len()
            );
            let Some(shape) = read.near.navmeshes.iter().find(|s| s.used && s.id == *id) else {
                continue;
            };
            for number in taken.iter().take(12) {
                let corners = shape.triangles[*number as usize];
                let c = corners.map(|corner| shape.vertices[corner as usize].map(f64::from));
                let middle = [
                    (c[0][0] + c[1][0] + c[2][0]) / 3.0,
                    (c[0][1] + c[1][1] + c[2][1]) / 3.0,
                    (c[0][2] + c[1][2] + c[2][2]) / 3.0,
                ];
                let Some((land, water)) = land_at(&read.near.ground, middle[0], middle[1]) else {
                    continue;
                };
                let mut over = Vec::new();
                for other in read.near.navmeshes.iter().filter(|s| s.used) {
                    for (at, tri) in other.triangles.iter().enumerate() {
                        let p = tri.map(|corner| other.vertices[corner as usize].map(f64::from));
                        let side = |a: [f64; 3], b: [f64; 3]| {
                            (b[0] - a[0]) * (middle[1] - a[1]) - (b[1] - a[1]) * (middle[0] - a[0])
                        };
                        let (s0, s1, s2) = (side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0]));
                        let inside = (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0)
                            || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
                        let height = (p[0][2] + p[1][2] + p[2][2]) / 3.0;
                        if inside && !(other.id == *id && at == *number as usize) {
                            over.push(format!(
                                "{} #{at} at {:.0} ({})",
                                other.id,
                                height - land,
                                other.plugin
                            ));
                        }
                    }
                }
                println!(
                    "    #{number} at {:.0},{:.0},{:.0}: {:.0} under the land, water {:?}; paths over the same spot (height over the land): {:?}",
                    middle[0],
                    middle[1],
                    middle[2],
                    land - middle[2],
                    water.map(|w| w - land),
                    over
                );
            }
        }
    }
}
