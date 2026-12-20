//! Read-only probes of the real setup: places whose paths are laid anew as
//! the window lays them (the box around the places lost on a broken mesh and
//! 512 units), looked at as a person looks at them. Each place prints what
//! the check says and what [`mallet_analysis::navmesh_repair::measure`]
//! finds (triangles in the air, in something solid, slivers, islands, seams
//! not joined, walkable ground left bare), and, where `LAID_PICTURES` names a
//! folder, a picture from above is written there. Nothing is written
//! anywhere else, except by `taken_back_read_back`, which makes a plugin in a
//! folder of its own in the temporary folder and removes it again.
//!
//! The things of the real setup that are probed (the plugins of mods, the
//! form numbers and positions of what was moved) are not kept in the
//! repository: they come from the environment (see [`probe_var`] and
//! [`harbour_moves`]).
//!
//! - `cargo test -p mallet-engine --release --lib lost_places_of_the_scan --
//!   --ignored --nocapture` runs the scan and prints, for the cells of
//!   `LAID_CELLS` ("world x,y;world x,y"), the places lost and the box the
//!   window would lay.
//! - `cargo test -p mallet-engine --release --lib laid_places -- --ignored
//!   --nocapture` lays the reference places below (`LAID_ONLY` limits them to
//!   those whose name holds it; `LAID_BOX` "world;x,y;west,south,east,north"
//!   lays another box).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::many_single_char_names,
    clippy::similar_names,
    clippy::format_push_string,
    clippy::type_complexity,
    clippy::cast_lossless
)]

use std::collections::BTreeMap;

use mallet_analysis::navmesh_repair::{Measured, measure, solid_triangles};
use mallet_core::facts::navmeshes::NavmeshShape;
use mallet_core::paths_between::PathState;
use mallet_core::reach::DestinationKind;

use super::probe::{Net, nearest, parts_of, proof_line};
use super::*;

/// A place laid anew as the window lays it.
struct Case {
    name: String,
    world: String,
    cell: [i32; 2],
    /// West, south, east, north.
    within: [i32; 4],
}

/// The reference places: the box is the one the window makes of the places
/// lost there on the reference setup (printed by `lost_places_of_the_scan`).
fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case {
            name: "riften-stables".to_owned(),
            world: "Tamriel".to_owned(),
            cell: [42, -23],
            within: RIFTEN_STABLES,
        },
        Case {
            name: "rift-retreat".to_owned(),
            world: "Tamriel".to_owned(),
            cell: [19, -18],
            within: RIFT_RETREAT,
        },
        Case {
            name: "windhelm-barracks".to_owned(),
            world: "WindhelmWorld".to_owned(),
            cell: [33, 9],
            within: WINDHELM_BARRACKS,
        },
    ];
    if let Ok(text) = std::env::var("LAID_BOX") {
        let parts: Vec<&str> = text.split(';').collect();
        let numbers = |text: &str| -> Vec<i32> {
            text.split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect()
        };
        if let [world, cell, within] = parts.as_slice() {
            let (cell, within) = (numbers(cell), numbers(within));
            if cell.len() == 2 && within.len() == 4 {
                cases.push(Case {
                    name: "box".to_owned(),
                    world: (*world).to_owned(),
                    cell: [cell[0], cell[1]],
                    within: [within[0], within[1], within[2], within[3]],
                });
            }
        }
    }
    cases
}

/// The boxes of the reference places (see [`cases`]).
const RIFTEN_STABLES: [i32; 4] = [171_395, -91_243, 172_506, -90_186];
const RIFT_RETREAT: [i32; 4] = [80_655, -71_027, 81_774, -69_627];
const WINDHELM_BARRACKS: [i32; 4] = [136_874, 36_510, 140_099, 40_733];

fn options() -> Option<ScanOptions> {
    let (game_dir, _) =
        mallet_game_bethesda::locate::game_dir(mallet_game_bethesda::Game::default())?;
    Some(ScanOptions {
        game_dir: Some(game_dir),
        ..ScanOptions::default()
    })
}

/// The scan's conflicts in the cells of `LAID_CELLS`: what is lost, and the
/// box the window lays for each cell.
#[test]
#[ignore = "reads the real setup"]
fn lost_places_of_the_scan() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let wanted: Vec<String> = std::env::var("LAID_CELLS")
        .unwrap_or_else(|_| "Tamriel 42,-23;Tamriel 19,-18;WindhelmWorld 33,9".to_owned())
        .split(';')
        .map(|each| each.trim().to_ascii_lowercase())
        .collect();
    let report = crate::scan(&options).unwrap();
    let mut boxes: BTreeMap<String, Vec<[i32; 2]>> = BTreeMap::new();
    for conflict in &report.path_conflicts {
        let key = match &conflict.location {
            PathLocation::Exterior { world, x, y } => {
                format!("{} {x},{y}", world.to_ascii_lowercase())
            }
            PathLocation::Interior { cell } => cell.to_ascii_lowercase(),
        };
        if !wanted.contains(&key) {
            continue;
        }
        println!(
            "{key}: mesh {} winner {} losers {:?} repairable {} state {}",
            conflict.navmesh,
            conflict.winner,
            conflict.losers,
            conflict.repairable,
            match &conflict.state {
                PathState::Broken { .. } => "broken",
                PathState::Works => "works",
                PathState::Repaired { .. } => "repaired",
                PathState::Unchecked => "unchecked",
            }
        );
        if let PathState::Broken { loser, lost } = &conflict.state {
            for place in lost {
                println!(
                    "    lost with {loser}: {:?} {:?} {:?} at {:?}",
                    place.how,
                    place.destination.kind,
                    place.destination.name,
                    place.destination.position
                );
                let [x, y, _] = place.destination.position;
                boxes.entry(key.clone()).or_default().push([x, y]);
            }
        }
    }
    for (key, points) in &boxes {
        let west = points.iter().map(|point| point[0]).min().unwrap() - 512;
        let south = points.iter().map(|point| point[1]).min().unwrap() - 512;
        let east = points.iter().map(|point| point[0]).max().unwrap() + 512;
        let north = points.iter().map(|point| point[1]).max().unwrap() + 512;
        println!("{key}: the window lays [{west}, {south}, {east}, {north}]");
    }
    for stack in &report.path_stacks {
        println!(
            "stack {} | {} / {} | {:?}",
            stack.place, stack.first, stack.second, stack.location
        );
    }
}

/// What the probe keeps of the world a place was laid over.
struct Kept {
    measured: Measured,
    models: Vec<Option<String>>,
    solids: Vec<(usize, [[f64; 3]; 3])>,
    region: Region,
    /// Triangles of the paths today that are gone with the repair, where
    /// the repair is no cut (a version taken back).
    gone: Vec<[[f64; 3]; 3]>,
}

/// The reference places laid anew, measured and drawn.
#[test]
#[ignore = "reads the real setup"]
fn laid_places() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let only = std::env::var("LAID_ONLY").unwrap_or_default();
    let pictures = std::env::var_os("LAID_PICTURES").map(std::path::PathBuf::from);
    for case in cases() {
        if !only.is_empty() && !case.name.contains(&only) {
            continue;
        }
        if case.within == [0, 0, 0, 0] {
            println!("{}: no box yet", case.name);
            continue;
        }
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: case.world.clone(),
                x: case.cell[0],
                y: case.cell[1],
            },
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some(case.within),
            }),
        };
        let started = std::time::Instant::now();
        let mut kept: Option<Kept> = None;
        let made = made_seen(&options, &build, &[], &[], &mut |seen| {
            let around = (
                [seen.region.min[0], seen.region.min[1]],
                [seen.region.max[0], seen.region.max[1]],
            );
            kept = Some(Kept {
                measured: measure(seen.near, seen.place, seen.built, seen.world, around),
                models: seen.models.clone(),
                solids: solid_triangles(seen.place, seen.world),
                region: seen.region,
                gone: Vec::new(),
            });
        });
        let made = match made {
            Ok(made) => made,
            Err(refusal) => {
                println!("{}: refused {refusal:?}", case.name);
                continue;
            }
        };
        let Some(kept) = kept else {
            continue;
        };
        let millis = started.elapsed().as_millis();
        report(
            &case.name,
            &case,
            &build,
            &made,
            &kept,
            millis,
            pictures.as_ref(),
        );
    }
}

/// A thing of the real setup that the probes look at, from the environment
/// variable `name`; nothing of it is kept in the repository. `None` when it
/// is not set (the probe then says so and goes on without it).
fn probe_var(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The moves the harbour probe lays the region with: the file named by
/// `MALLET_PROBE_HARBOUR_MOVES` holds one move per line, as
/// `plugin;form number;x,y,z;dx,dy,dz` (the form number without the load
/// order byte, where the thing stood and how far it was moved); empty lines
/// and lines starting with `#` are skipped. Keep the file outside the
/// repository. Without the variable there are no moves.
fn harbour_moves() -> Vec<ObjectMove> {
    let Some(path) = probe_var("MALLET_PROBE_HARBOUR_MOVES") else {
        println!("MALLET_PROBE_HARBOUR_MOVES is not set: no moves");
        return Vec::new();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            println!("the moves file {path} cannot be read: {error}");
            return Vec::new();
        }
    };
    let triple = |text: &str| -> Option<[i32; 3]> {
        let mut parts = text.split(',').map(|part| part.trim().parse::<i32>());
        Some([
            parts.next()?.ok()?,
            parts.next()?.ok()?,
            parts.next()?.ok()?,
        ])
    };
    let mut moves = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut fields = line.split(';').map(str::trim);
        let (Some(plugin), Some(id), Some(from), Some(offset)) = (
            fields.next(),
            fields.next().and_then(|id| id.parse::<u32>().ok()),
            fields.next().and_then(triple),
            fields.next().and_then(triple),
        ) else {
            println!("a line of the moves file is skipped: {line}");
            continue;
        };
        moves.push(ObjectMove {
            object: ObjectRef {
                plugin: plugin.to_owned(),
                local_id: id,
            },
            cell: None,
            from,
            offset,
            turn: 0,
            teleport: None,
            restore: None,
        });
    }
    moves
}

/// The Solitude harbour laid anew as the window laid it: the region around
/// the moved longboat with the moves of `MALLET_PROBE_HARBOUR_MOVES`. Says
/// what the new triangles stand on (the moved deck or not) and which places
/// are reached; the box laid is `MALLET_PROBE_HARBOUR_WITHIN` ("west,south,east,north").
/// `LAID_STILL` (set to anything) lays it without the moves.
/// `cargo test -p mallet-engine --release --lib the_moved_longboat_laid --
/// --ignored --nocapture`.
#[test]
#[ignore = "reads the real setup"]
fn the_moved_longboat_laid() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let pictures = std::env::var_os("LAID_PICTURES").map(std::path::PathBuf::from);
    let moves = if std::env::var_os("LAID_STILL").is_some() {
        Vec::new()
    } else {
        harbour_moves()
    };
    let case = Case {
        name: "harbour-moved-boat".to_owned(),
        world: "Tamriel".to_owned(),
        cell: [-16, 22],
        within: probe_var("MALLET_PROBE_HARBOUR_WITHIN")
            .and_then(|text| {
                let numbers: Vec<i32> = text
                    .split(',')
                    .filter_map(|part| part.trim().parse().ok())
                    .collect();
                <[i32; 4]>::try_from(numbers).ok()
            })
            .unwrap_or([0, 0, 0, 0]),
    };
    let build = PathBuild {
        location: PathLocation::Exterior {
            world: case.world.clone(),
            x: case.cell[0],
            y: case.cell[1],
        },
        plugin: String::new(),
        objects: harbour_moves()
            .into_iter()
            .map(|each| each.object)
            .collect(),
        relay: Some(mallet_core::path_build::PathRelay {
            hidden: Vec::new(),
            moves: moves.clone(),
            within: Some(case.within),
        }),
    };
    let started = std::time::Instant::now();
    let mut kept: Option<Kept> = None;
    let made = made_seen(&options, &build, &[], &moves, &mut |seen| {
        let around = (
            [seen.region.min[0], seen.region.min[1]],
            [seen.region.max[0], seen.region.max[1]],
        );
        for (object, model) in seen.world.iter().zip(&seen.models) {
            if moves.iter().any(|each| {
                each.object.local_id == object.object.id.local_id
                    && each
                        .object
                        .plugin
                        .eq_ignore_ascii_case(&object.object.id.plugin)
            }) {
                println!(
                    "   boat part {} {:?} at {:?} collision {}",
                    object.object.id.local_id,
                    model,
                    object.object.position,
                    object.mesh.is_some()
                );
            }
        }
        kept = Some(Kept {
            measured: measure(seen.near, seen.place, seen.built, seen.world, around),
            models: seen.models.clone(),
            solids: solid_triangles(seen.place, seen.world),
            region: seen.region,
            gone: Vec::new(),
        });
    });
    let made = match made {
        Ok(made) => made,
        Err(refusal) => {
            println!("refused {refusal:?}");
            return;
        }
    };
    let Some(kept) = kept else {
        return;
    };
    report(
        &case.name,
        &case,
        &build,
        &made,
        &kept,
        started.elapsed().as_millis(),
        pictures.as_ref(),
    );
}

/// What is printed and drawn of one place: the check, the measures, what the
/// new triangles stand on, the places in the box, the versions of the meshes.
fn report(
    name: &str,
    case: &Case,
    build: &PathBuild,
    made: &Made,
    kept: &Kept,
    millis: u128,
    pictures: Option<&std::path::PathBuf>,
) {
    let check = crate::path_build::describe(build, made);
    println!(
        "== {name} ({} {},{}) box {:?} | {millis} ms",
        case.world, case.cell[0], case.cell[1], case.within
    );
    println!(
        "   check: taken out {} (inside buildings {}) laid {} ({} m2) joined {} given back {} | steps across {} | apart {} | joints {:?}",
        check.taken_out,
        check.inside_buildings,
        check.laid,
        check.laid_square_metres,
        check.joined,
        made.built.given_back,
        made.built.steps_across,
        made.built
            .repair
            .laid
            .iter()
            .filter(|laid| laid.joined == 0)
            .count(),
        check.joints,
    );
    println!(
        "   reached again {:?} | lost {:?}",
        check.reached, check.lost
    );
    println!("   {}", proof_line(name, build, made));
    println!("   MEASURE {}", kept.measured.line());
    // What the new triangles stand on, where that is not the land, and
    // what stands in them.
    let name_of = |index: usize| -> String {
        kept.models
            .get(index)
            .cloned()
            .flatten()
            .unwrap_or_else(|| "(no model)".to_owned())
    };
    let mut on: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut blockers: BTreeMap<String, usize> = BTreeMap::new();
    let mut floating_on_land = 0usize;
    for triangle in &kept.measured.triangles {
        match triangle.stands_on {
            Some(index) => {
                let entry = on.entry(name_of(index)).or_default();
                entry.0 += 1;
                entry.1 += usize::from(triangle.floating);
            }
            None => floating_on_land += usize::from(triangle.floating),
        }
        if let Some(index) = triangle.blocked_by {
            *blockers.entry(name_of(index)).or_default() += 1;
        }
    }
    println!("   floating over the land or nothing: {floating_on_land}");
    for (model, (count, floating)) in &on {
        println!("   stands on {model}: {count} triangles, {floating} floating");
    }
    for (model, count) in &blockers {
        println!("   blocked by {model}: {count} triangles");
    }
    for triangle in kept
        .measured
        .triangles
        .iter()
        .filter(|each| each.floating || each.blocked)
        .take(40)
    {
        let middle = [0, 1, 2].map(|axis| {
            (triangle
                .corners
                .iter()
                .map(|corner| corner[axis])
                .sum::<f64>()
                / 3.0)
                .round()
        });
        println!(
            "      {} {} at {middle:?} area {:.0} above {:.0}",
            if triangle.floating { "FLOATING" } else { "" },
            if triangle.blocked { "BLOCKED" } else { "" },
            triangle.area,
            triangle.above
        );
    }
    for hole in &kept.measured.holes {
        println!(
            "      hole {:.1} m2 at {:?}",
            hole.area / 4900.0,
            hole.centre.map(f64::round)
        );
    }
    // Every door and piece of furniture in the region: how far the paths
    // lie from it before and after, and whether it is in the main net.
    let (before, after) = (Net::of(made, false), Net::of(made, true));
    let parts = parts_of(&after);
    let largest = parts
        .iter()
        .map(std::collections::HashSet::len)
        .max()
        .unwrap_or(0);
    for destination in &made.destinations {
        let [x, y, _] = destination.position;
        let [west, south, east, north] = case.within;
        if x < west || x > east || y < south || y > north {
            continue;
        }
        if !matches!(
            destination.kind,
            DestinationKind::Door | DestinationKind::Furniture | DestinationKind::MapMarker
        ) {
            continue;
        }
        let at = destination.position.map(f64::from);
        let old = nearest(&before, at);
        let new = nearest(&after, at);
        let part = new.and_then(|(_, key, _)| {
            parts
                .iter()
                .find(|part| part.contains(&key))
                .map(std::collections::HashSet::len)
        });
        println!(
            "   place {:?} {:?} ({}) at {:?}: nearest before {:?}, after {:?}, part of {:?} of {largest}",
            destination.kind,
            destination.name,
            destination.plugin,
            destination.position,
            old.map(|found| (found.0.round(), found.2.round())),
            new.map(|found| (found.0.round(), found.2.round())),
            part
        );
    }
    versions(made, case.within);
    if let Some(folder) = pictures {
        let path = folder.join(format!("{name}.png"));
        let picture = draw(made, kept);
        match std::fs::write(&path, picture) {
            Ok(()) => println!("   picture {}", path.display()),
            Err(error) => println!("   picture not written: {error}"),
        }
    }
}

/// Every version of every mesh with triangles in the box: whose it is,
/// whether the game uses it, how many triangles it has in the box in each
/// band of 128 units of height, and how many parts those fall into within
/// the version (links into other meshes are not followed).
fn versions(made: &Made, [west, south, east, north]: [i32; 4]) {
    use mallet_core::facts::navmeshes::Beyond;
    for shape in &made.near.navmeshes {
        let mut inside: Vec<u32> = Vec::new();
        let mut bands: BTreeMap<i64, usize> = BTreeMap::new();
        for number in 0..shape.triangles.len() as u32 {
            let Some(corners) = corners_of(shape, number) else {
                continue;
            };
            let middle = [0, 1, 2].map(|axis| corners.iter().map(|c| c[axis]).sum::<f64>() / 3.0);
            if middle[0] >= f64::from(west)
                && middle[0] <= f64::from(east)
                && middle[1] >= f64::from(south)
                && middle[1] <= f64::from(north)
            {
                inside.push(number);
                *bands
                    .entry((middle[2] / 128.0).floor() as i64 * 128)
                    .or_default() += 1;
            }
        }
        if inside.is_empty() {
            continue;
        }
        // Parts of the whole version, and which hold triangles of the box.
        let mut part = vec![usize::MAX; shape.triangles.len()];
        let mut sizes: Vec<usize> = Vec::new();
        for start in 0..shape.triangles.len() {
            if part[start] != usize::MAX {
                continue;
            }
            let number = sizes.len();
            let mut size = 0;
            let mut open = vec![start];
            part[start] = number;
            while let Some(at) = open.pop() {
                size += 1;
                for beyond in &shape.edges[at] {
                    if let Beyond::Triangle(other) = beyond
                        && part[*other as usize] == usize::MAX
                    {
                        part[*other as usize] = number;
                        open.push(*other as usize);
                    }
                }
            }
            sizes.push(size);
        }
        let mut held: BTreeMap<usize, usize> = BTreeMap::new();
        for number in &inside {
            *held.entry(part[*number as usize]).or_default() += 1;
        }
        let parts: Vec<String> = held
            .iter()
            .map(|(number, count)| format!("{count} of part with {}", sizes[*number]))
            .collect();
        println!(
            "   version {:?} by {} used {} | {} triangles, {} in the box | bands {:?} | {}",
            shape.id,
            shape.plugin,
            shape.used,
            shape.triangles.len(),
            inside.len(),
            bands,
            parts.join(", ")
        );
    }
}

/// A picture from above.
struct Canvas {
    wide: usize,
    high: usize,
    rgb: Vec<u8>,
    /// Game units to a pixel.
    units: f64,
    min: [f64; 2],
}

impl Canvas {
    fn pixel(&self, at: [f64; 3]) -> (f64, f64) {
        (
            (at[0] - self.min[0]) / self.units,
            self.high as f64 - 1.0 - (at[1] - self.min[1]) / self.units,
        )
    }

    fn blend(&mut self, x: i64, y: i64, colour: [u8; 3], share: f64) {
        if x < 0 || y < 0 || x >= self.wide as i64 || y >= self.high as i64 {
            return;
        }
        let at = (y as usize * self.wide + x as usize) * 3;
        for (slot, value) in self.rgb[at..at + 3].iter_mut().zip(colour) {
            *slot = (f64::from(*slot) * (1.0 - share) + f64::from(value) * share).round() as u8;
        }
    }

    fn fill(&mut self, corners: &[[f64; 3]; 3], colour: [u8; 3], share: f64) {
        let points = corners.map(|corner| self.pixel(corner));
        let (mut left, mut right, mut top, mut bottom) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (x, y) in points {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
        let side = |a: (f64, f64), b: (f64, f64), p: (f64, f64)| {
            (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
        };
        for y in top.floor() as i64..=bottom.ceil() as i64 {
            for x in left.floor() as i64..=right.ceil() as i64 {
                let p = (x as f64 + 0.5, y as f64 + 0.5);
                let signs = [
                    side(points[0], points[1], p),
                    side(points[1], points[2], p),
                    side(points[2], points[0], p),
                ];
                if signs.iter().all(|s| *s >= 0.0) || signs.iter().all(|s| *s <= 0.0) {
                    self.blend(x, y, colour, share);
                }
            }
        }
    }

    fn line(&mut self, from: [f64; 3], to: [f64; 3], colour: [u8; 3]) {
        let (a, b) = (self.pixel(from), self.pixel(to));
        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let share = step as f64 / steps as f64;
            self.blend(
                (a.0 + (b.0 - a.0) * share).round() as i64,
                (a.1 + (b.1 - a.1) * share).round() as i64,
                colour,
                1.0,
            );
        }
    }

    fn outline(&mut self, corners: &[[f64; 3]; 3], colour: [u8; 3]) {
        for edge in 0..3 {
            self.line(corners[edge], corners[(edge + 1) % 3], colour);
        }
    }

    fn ring(&mut self, at: [f64; 3], radius: f64, colour: [u8; 3]) {
        let (x, y) = self.pixel(at);
        for step in 0..120 {
            let angle = f64::from(step) * std::f64::consts::TAU / 120.0;
            for width in [0.0, 1.0] {
                self.blend(
                    (x + (radius + width) * angle.cos()).round() as i64,
                    (y + (radius + width) * angle.sin()).round() as i64,
                    colour,
                    1.0,
                );
            }
        }
    }
}

fn corners_of(shape: &NavmeshShape, number: u32) -> Option<[[f64; 3]; 3]> {
    mallet_analysis::navmesh_repair::triangle_corners(shape, number)
}

/// The picture of a place laid anew, as a PNG: the land in greys by height,
/// what stands on it in browns (the higher the darker), the paths that stay
/// with blue edges, the triangles taken out with orange edges, those given
/// back with white edges, the new ones filled green (red where they hang in
/// the air, magenta where something stands in them, yellow where they are an
/// island), holes as cyan crosses, doors and furniture as yellow rings, the
/// region as a white box.
fn draw(made: &Made, kept: &Kept) -> Vec<u8> {
    let margin = 320.0;
    let mut min = [kept.region.min[0] - margin, kept.region.min[1] - margin];
    let mut max = [kept.region.max[0] + margin, kept.region.max[1] + margin];
    // `LAID_ZOOM` ("west,south,east,north") draws that window instead.
    if let Ok(text) = std::env::var("LAID_ZOOM") {
        let numbers: Vec<f64> = text
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        if let [west, south, east, north] = numbers.as_slice() {
            min = [*west, *south];
            max = [*east, *north];
        }
    }
    let span = (max[0] - min[0]).max(max[1] - min[1]);
    let units = (span / 1500.0).max(0.25);
    let wide = ((max[0] - min[0]) / units).ceil() as usize;
    let high = ((max[1] - min[1]) / units).ceil() as usize;
    let mut canvas = Canvas {
        wide,
        high,
        rgb: vec![0; wide * high * 3],
        units,
        min,
    };
    let place = made
        .near
        .navmeshes
        .iter()
        .find(|shape| shape.used)
        .map(|shape| shape.place.clone());
    // The land, and over it the highest solid of each pixel.
    let mut land = vec![f64::NAN; wide * high];
    let (mut lowest, mut highest) = (f64::MAX, f64::MIN);
    if let Some(place) = &place {
        for row in 0..high {
            for column in 0..wide {
                let x = min[0] + (column as f64 + 0.5) * units;
                let y = min[1] + ((high - 1 - row) as f64 + 0.5) * units;
                if let Some(height) =
                    mallet_analysis::navmesh_repair::land_height(&made.near, place, x, y)
                {
                    land[row * wide + column] = height;
                    lowest = lowest.min(height);
                    highest = highest.max(height);
                }
            }
        }
    }
    let mut solid = vec![f64::NAN; wide * high];
    for (_, corners) in &kept.solids {
        let points = corners.map(|corner| canvas.pixel(corner));
        let (mut left, mut right, mut top, mut bottom) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (x, y) in points {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
        }
        if right < 0.0 || bottom < 0.0 || left > wide as f64 || top > high as f64 {
            continue;
        }
        let area = (points[1].0 - points[0].0) * (points[2].1 - points[0].1)
            - (points[1].1 - points[0].1) * (points[2].0 - points[0].0);
        if area.abs() < 1e-9 {
            continue;
        }
        for y in (top.floor() as i64).max(0)..=(bottom.ceil() as i64).min(high as i64 - 1) {
            for x in (left.floor() as i64).max(0)..=(right.ceil() as i64).min(wide as i64 - 1) {
                let p = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((points[1].0 - p.0) * (points[2].1 - p.1)
                    - (points[1].1 - p.1) * (points[2].0 - p.0))
                    / area;
                let w1 = ((points[2].0 - p.0) * (points[0].1 - p.1)
                    - (points[2].1 - p.1) * (points[0].0 - p.0))
                    / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let height = w0 * corners[0][2] + w1 * corners[1][2] + w2 * corners[2][2];
                let slot = &mut solid[y as usize * wide + x as usize];
                if slot.is_nan() || height > *slot {
                    *slot = height;
                }
            }
        }
    }
    for index in 0..wide * high {
        let ground = land[index];
        let grey = if ground.is_nan() {
            20.0
        } else {
            50.0 + 70.0 * (ground - lowest) / (highest - lowest).max(1.0)
        };
        let mut colour = [grey, grey, grey];
        let over = solid[index]
            - if ground.is_nan() {
                solid[index]
            } else {
                ground
            };
        if !solid[index].is_nan() && (ground.is_nan() || over > 12.0) {
            colour = if over > 200.0 {
                [70.0, 40.0, 25.0]
            } else if over > 64.0 {
                [120.0, 75.0, 40.0]
            } else {
                [170.0, 130.0, 80.0]
            };
        }
        for (slot, value) in canvas.rgb[index * 3..index * 3 + 3].iter_mut().zip(colour) {
            *slot = value as u8;
        }
    }
    // The paths.
    let restored = &made.built.restored;
    for (index, shape) in made.near.navmeshes.iter().enumerate() {
        if !shape.used {
            continue;
        }
        let repaired = made
            .built
            .repair
            .navmeshes
            .iter()
            .find(|mesh| mesh.navmesh == index);
        let drawn = repaired.map_or(shape, |mesh| &mesh.after);
        for number in 0..drawn.triangles.len() as u32 {
            if repaired.is_some_and(|mesh| mesh.added.contains(&number)) {
                continue;
            }
            let Some(corners) = corners_of(drawn, number) else {
                continue;
            };
            let cut = repaired.is_some_and(|mesh| mesh.removed.contains(&number));
            if cut {
                canvas.outline(&corners, [255, 140, 0]);
            } else if restored.contains(&(index, number)) {
                canvas.fill(&corners, [255, 255, 255], 0.12);
                canvas.outline(&corners, [255, 255, 255]);
            } else {
                canvas.fill(&corners, [60, 140, 255], 0.10);
                canvas.outline(&corners, [60, 140, 255]);
            }
        }
    }
    for corners in &kept.gone {
        canvas.outline(corners, [255, 140, 0]);
    }
    let after = Net::of(made, true);
    let parts = parts_of(&after);
    let largest = parts
        .iter()
        .max_by_key(|part| part.len())
        .cloned()
        .unwrap_or_default();
    let position: BTreeMap<usize, usize> = made
        .near
        .navmeshes
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.used)
        .enumerate()
        .map(|(position, (index, _))| (index, position))
        .collect();
    for triangle in &kept.measured.triangles {
        let island = triangle
            .navmesh
            .and_then(|mesh| position.get(&mesh))
            .is_some_and(|mesh| !largest.contains(&(*mesh, triangle.number)));
        let colour = if triangle.floating {
            [255, 30, 30]
        } else if triangle.blocked {
            [255, 0, 255]
        } else if island {
            [255, 230, 0]
        } else {
            [0, 220, 120]
        };
        canvas.fill(&triangle.corners, colour, 0.45);
        canvas.outline(&triangle.corners, [0, 90, 40]);
    }
    for hole in &kept.measured.holes {
        let [x, y, z] = hole.centre;
        let arm = 6.0 * units;
        canvas.line([x - arm, y, z], [x + arm, y, z], [0, 255, 255]);
        canvas.line([x, y - arm, z], [x, y + arm, z], [0, 255, 255]);
    }
    for destination in &made.destinations {
        let colour = match destination.kind {
            DestinationKind::Door => [255, 255, 0],
            DestinationKind::Furniture => [255, 200, 120],
            _ => continue,
        };
        canvas.ring(destination.position.map(f64::from), 5.0, colour);
    }
    let (low, top) = (kept.region.min, kept.region.max);
    let box_corners = [
        [low[0], low[1], 0.0],
        [top[0], low[1], 0.0],
        [top[0], top[1], 0.0],
        [low[0], top[1], 0.0],
    ];
    for edge in 0..4 {
        canvas.line(
            box_corners[edge],
            box_corners[(edge + 1) % 4],
            [255, 255, 255],
        );
    }
    crate::png::encode_rgb(wide as u32, high as u32, &canvas.rgb).unwrap_or_default()
}

/// What the check of the paths between mods says of the meshes of the
/// reference places: the repair it plans, or why it refuses one.
#[test]
#[ignore = "reads the real setup"]
fn fix_checks() {
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    for (navmesh, world, x, y) in [
        ("skyrim.esm:0E0BCB", "Tamriel", 42, -23),
        ("skyrim.esm:0F4C48", "Tamriel", 19, -18),
        // The bar: the barracks at Windhelm, repaired by a graft before the
        // take-back was widened, and to stay so.
        ("skyrim.esm:02B076", "WindhelmWorld", 33, 9),
    ] {
        let location = PathLocation::Exterior {
            world: world.to_owned(),
            x,
            y,
        };
        match crate::paths_between::path_fix(&options, navmesh, &location) {
            Some(check) => println!(
                "{navmesh}: winner {} fix {:?} | removed {} added {} | restores {:?} | still lost {:?} | writes {:?}",
                check.winner,
                check.fix,
                check.removed.len(),
                check.added.len(),
                check
                    .restores
                    .iter()
                    .map(|place| place.destination.name.clone())
                    .collect::<Vec<_>>(),
                check
                    .still_lost
                    .iter()
                    .map(|place| place.destination.name.clone())
                    .collect::<Vec<_>>(),
                check.writes
            ),
            None => println!("{navmesh}: no check"),
        }
    }
}

/// Why taking the loser's version back is refused for the meshes of the
/// reference places (the check of the paths between mods without the graft),
/// and which plugins build on which.
#[test]
#[ignore = "reads the real setup"]
fn take_back_refusals() {
    use mallet_analysis::paths_between::{Checks, Plugins, plan_with};
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let game = options.game().unwrap();
    for (local_id, world, x, y) in [
        (0x0E_0BCB_u32, "Tamriel", 42, -23),
        (0x0F_4C48, "Tamriel", 19, -18),
    ] {
        let mut around = Around::default();
        let cells = around.worlds.entry(world.to_owned()).or_default();
        for dx in -1..=1 {
            for dy in -1..=1 {
                cells.insert((x + dx, y + dy));
            }
        }
        let (near, ancestry) = {
            let reader = reader(&options).unwrap();
            let mut reader = reader.lock().unwrap();
            let (near, _, _) = reader.navmeshes_to_repair_swimming(&around);
            (near, reader.ancestry().clone())
        };
        let shapes: Vec<&NavmeshShape> = near
            .navmeshes
            .iter()
            .filter(|shape| shape.id.local_id == local_id && shape.id.plugin == "skyrim.esm")
            .collect();
        let neighbours: Vec<&NavmeshShape> = near
            .navmeshes
            .iter()
            .filter(|shape| shape.used && shape.id.local_id != local_id)
            .collect();
        let connected = |door: &RecordId| {
            neighbours
                .iter()
                .any(|shape| shape.doors.iter().any(|(_, known)| known == door))
        };
        let builds_on = |plugin: &str, master: &str| ancestry.builds_on(plugin, master);
        let official = |plugin: &str| game.is_official(plugin);
        let plugins = Plugins {
            builds_on: &builds_on,
            official: &official,
        };
        // Every mesh around with several versions: which have the same triangles.
        {
            let mut by_id: BTreeMap<String, Vec<&NavmeshShape>> = BTreeMap::new();
            for shape in &near.navmeshes {
                by_id.entry(shape.id.to_string()).or_default().push(shape);
            }
            for (id, list) in &by_id {
                if list.len() < 2 {
                    continue;
                }
                let sign = |shape: &NavmeshShape| -> u64 {
                    let mut keys: Vec<[[i32; 3]; 3]> = shape
                        .triangles
                        .iter()
                        .map(|t| {
                            let mut k = [0usize, 1, 2].map(|i| shape.vertices[t[i] as usize]);
                            k.sort_unstable();
                            k
                        })
                        .collect();
                    keys.sort_unstable();
                    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
                    for value in keys.iter().flatten().flatten() {
                        hash = (hash ^ (*value as u32 as u64)).wrapping_mul(0x0100_0000_01b3);
                    }
                    hash
                };
                let line: Vec<String> = list
                    .iter()
                    .map(|shape| {
                        format!(
                            "{}{} {} tris {:04x} doors {}",
                            if shape.used { "*" } else { "" },
                            shape.plugin,
                            shape.triangles.len(),
                            sign(shape) & 0xffff,
                            shape.doors.len()
                        )
                    })
                    .collect();
                println!("   mesh {id}: {}", line.join(" | "));
            }
        }
        for shape in &shapes {
            let on: Vec<&str> = shapes
                .iter()
                .filter(|other| builds_on(&shape.plugin, &other.plugin))
                .map(|other| other.plugin.as_str())
                .collect();
            println!(
                "{:06X} {} ({} triangles, {} doors, official {}) builds on {on:?}",
                local_id,
                shape.plugin,
                shape.triangles.len(),
                shape.doors.len(),
                official(&shape.plugin)
            );
        }
        for (index, shape) in shapes.iter().enumerate() {
            if index + 1 == shapes.len() || official(&shape.plugin) {
                continue;
            }
            println!(
                "   taking {} back: {:?}",
                shape.plugin,
                mallet_analysis::paths_between::why_not_taken_back(
                    &shapes,
                    index,
                    &neighbours,
                    &plugins
                )
            );
        }
        // The links taking each back would break, and the edges of that
        // version that end at one of the link's corners.
        for (index, shape) in shapes.iter().enumerate() {
            if index + 1 == shapes.len() || official(&shape.plugin) {
                continue;
            }
            for (pair, neighbour, triangle) in
                mallet_analysis::paths_between::links_lost_taking_back(&shapes, index, &neighbours)
            {
                println!(
                    "   {} would break the link over {pair:?} to {neighbour:?} triangle {triangle}",
                    shape.plugin
                );
                for number in 0..shape.triangles.len() as u32 {
                    let Some(corners) = corners_of(shape, number) else {
                        continue;
                    };
                    for edge in 0..3 {
                        let (a, b) = (corners[edge], corners[(edge + 1) % 3]);
                        let touches = |p: [f64; 3]| {
                            pair.iter().any(|q| {
                                (p[0] - f64::from(q[0])).abs() < 1.5
                                    && (p[1] - f64::from(q[1])).abs() < 1.5
                            })
                        };
                        let free = !matches!(
                            shape.edges[number as usize][edge],
                            mallet_core::facts::navmeshes::Beyond::Triangle(_)
                        );
                        if free && (touches(a) || touches(b)) {
                            println!(
                                "      its triangle {number} edge {:?} - {:?} leads to {:?}",
                                a.map(f64::round),
                                b.map(f64::round),
                                shape.edges[number as usize][edge]
                            );
                        }
                    }
                }
            }
        }
        // The winner's doors: whether the earlier versions have the triangle.
        if let Some(winner) = shapes.last() {
            for (triangle, door) in &winner.doors {
                let corners = corners_of(winner, *triangle);
                let mut line = format!(
                    "   winner door {door:?} on triangle {triangle} {:?}:",
                    corners.map(|c| c.map(|p| p.map(f64::round)))
                );
                for shape in &shapes {
                    let has_door = shape.doors.iter().any(|(_, known)| known == door);
                    let same = (0..shape.triangles.len() as u32).find(|number| {
                        let (Some(mut a), Some(mut b)) = (corners_of(shape, *number), corners)
                        else {
                            return false;
                        };
                        a.sort_by(|x, y| x.partial_cmp(y).unwrap());
                        b.sort_by(|x, y| x.partial_cmp(y).unwrap());
                        a == b
                    });
                    line.push_str(&format!(
                        " [{} door {has_door} same triangle {same:?}]",
                        shape.plugin
                    ));
                }
                println!("{line}");
            }
        }
        let plan = plan_with(
            &shapes,
            &neighbours,
            &connected,
            &plugins,
            Checks {
                graft: false,
                objects: &[],
                exclude: &[],
            },
        );
        println!(
            "{local_id:06X}: take back or doors: {:?} (before {:?})",
            plan.fix, plan.refused_before
        );
    }
}

/// The reference places with the loser's version of their mesh taken back,
/// whatever the check of the paths between mods says of it: measured and
/// drawn as the places laid anew are, to compare the two repairs.
#[test]
#[ignore = "reads the real setup"]
fn taken_back_places() {
    use mallet_analysis::navmesh_repair::{Built, RepairedNavmesh};
    use std::collections::BTreeSet;
    let Some(options) = options() else {
        println!("no game found");
        return;
    };
    let pictures = std::env::var_os("LAID_PICTURES").map(std::path::PathBuf::from);
    let all = cases();
    for (name, case, local_id, loser_var) in [
        (
            "riften-stables-back",
            &all[0],
            0x0E_0BCB_u32,
            "MALLET_PROBE_LOSER_STABLES",
        ),
        (
            "rift-retreat-back",
            &all[1],
            0x0F_4C48,
            "MALLET_PROBE_LOSER_RETREAT",
        ),
    ] {
        let Some(loser) = probe_var(loser_var) else {
            println!("{name}: {loser_var} (the plugin whose version is taken back) is not set");
            continue;
        };
        let loser = loser.as_str();
        let build = PathBuild {
            location: PathLocation::Exterior {
                world: case.world.clone(),
                x: case.cell[0],
                y: case.cell[1],
            },
            plugin: String::new(),
            objects: Vec::new(),
            relay: Some(mallet_core::path_build::PathRelay {
                hidden: Vec::new(),
                moves: Vec::new(),
                within: Some(case.within),
            }),
        };
        let mut found: Option<(Kept, Built)> = None;
        let made = made_seen(&options, &build, &[], &[], &mut |seen| {
            let near = seen.near;
            let is_it = |shape: &NavmeshShape| {
                shape.id.local_id == local_id && shape.id.plugin == "skyrim.esm"
            };
            let shapes: Vec<&NavmeshShape> =
                near.navmeshes.iter().filter(|shape| is_it(shape)).collect();
            let neighbours: Vec<&NavmeshShape> = near
                .navmeshes
                .iter()
                .filter(|shape| shape.used && !is_it(shape))
                .collect();
            let Some(loser_at) = shapes
                .iter()
                .position(|shape| shape.plugin.eq_ignore_ascii_case(loser))
            else {
                return;
            };
            let Some((after, neighbours_after)) =
                mallet_analysis::paths_between::taken_back_anyway(&shapes, loser_at, &neighbours)
            else {
                return;
            };
            let key = |shape: &NavmeshShape, number: u32| {
                let mut corners = corners_of(shape, number)?.map(|c| c.map(|v| v as i64));
                corners.sort_unstable();
                Some(corners)
            };
            let place_of = |id: &RecordId| {
                near.navmeshes
                    .iter()
                    .position(|shape| shape.used && shape.id == *id)
            };
            let Some(winner_at) = place_of(&after.id) else {
                return;
            };
            let winner = &near.navmeshes[winner_at];
            let winner_keys: BTreeSet<_> = (0..winner.triangles.len() as u32)
                .filter_map(|number| key(winner, number))
                .collect();
            let after_keys: BTreeSet<_> = (0..after.triangles.len() as u32)
                .filter_map(|number| key(&after, number))
                .collect();
            let added: Vec<u32> = (0..after.triangles.len() as u32)
                .filter(|number| key(&after, *number).is_some_and(|k| !winner_keys.contains(&k)))
                .collect();
            let gone: Vec<[[f64; 3]; 3]> = (0..winner.triangles.len() as u32)
                .filter(|number| key(winner, *number).is_some_and(|k| !after_keys.contains(&k)))
                .filter_map(|number| corners_of(winner, number))
                .collect();
            let mut built = Built::default();
            let repaired = |navmesh: usize, after: NavmeshShape, added: Vec<u32>| RepairedNavmesh {
                navmesh,
                after,
                removed: BTreeSet::new(),
                added,
                water: BTreeSet::new(),
                moved: BTreeSet::new(),
                blocked: BTreeSet::new(),
            };
            println!(
                "{name}: {} triangles of its own, {} of the winner's gone, {} neighbours change",
                added.len(),
                gone.len(),
                neighbours_after.len()
            );
            built
                .repair
                .navmeshes
                .push(repaired(winner_at, after, added));
            for changed in neighbours_after {
                if let Some(at) = place_of(&changed.id) {
                    built
                        .repair
                        .navmeshes
                        .push(repaired(at, changed, Vec::new()));
                }
            }
            built.repair.navmeshes.sort_by_key(|mesh| mesh.navmesh);
            let around = (
                [seen.region.min[0], seen.region.min[1]],
                [seen.region.max[0], seen.region.max[1]],
            );
            found = Some((
                Kept {
                    measured: measure(near, seen.place, &built, seen.world, around),
                    models: seen.models.clone(),
                    solids: solid_triangles(seen.place, seen.world),
                    region: seen.region,
                    gone,
                },
                built,
            ));
        });
        let (Ok(made), Some((kept, built))) = (made, found) else {
            println!("{name}: not made");
            continue;
        };
        let made = Made {
            near: made.near,
            destinations: made.destinations,
            around: made.around,
            built,
        };
        report(name, case, &build, &made, &kept, 0, pictures.as_ref());
    }
}

/// What each version of the meshes around Riften Stables changed of the
/// game's: the triangles it took out and laid, where, and whether two
/// versions changed the same triangles.
#[test]
#[ignore = "reads the real setup"]
fn version_changes_at_riften() {
    use std::collections::BTreeSet;
    let Some(options) = options() else {
        return;
    };
    let mut around = Around::default();
    let cells = around.worlds.entry("Tamriel".to_owned()).or_default();
    for dx in -2..=1 {
        for dy in -1..=1 {
            cells.insert((42 + dx, -23 + dy));
        }
    }
    let near = {
        let reader = reader(&options).unwrap();
        let reader = reader.lock().unwrap();
        reader.navmeshes_to_repair_swimming(&around).0
    };
    let key = |shape: &NavmeshShape, number: u32| {
        let mut corners = corners_of(shape, number)?.map(|c| c.map(|v| v as i64));
        corners.sort_unstable();
        Some(corners)
    };
    let keys = |shape: &NavmeshShape| -> BTreeSet<[[i64; 3]; 3]> {
        (0..shape.triangles.len() as u32)
            .filter_map(|number| key(shape, number))
            .collect()
    };
    for local_id in [0x0E_0BCB_u32, 0x10_4FC3, 0x10_4FC5, 0x0E_0BC4] {
        let versions: Vec<&NavmeshShape> = near
            .navmeshes
            .iter()
            .filter(|shape| shape.id.local_id == local_id && shape.id.plugin == "skyrim.esm")
            .collect();
        let Some(base) = versions.first() else {
            continue;
        };
        let base_keys = keys(base);
        println!("mesh {local_id:06X}");
        let mut touched: Vec<(String, BTreeSet<[[i64; 3]; 3]>, BTreeSet<[[i64; 3]; 3]>)> =
            Vec::new();
        for version in versions.iter().skip(1) {
            let own = keys(version);
            let removed: BTreeSet<_> = base_keys.difference(&own).copied().collect();
            let added: BTreeSet<_> = own.difference(&base_keys).copied().collect();
            let bounds = |set: &BTreeSet<[[i64; 3]; 3]>| {
                let xs: Vec<i64> = set.iter().flatten().map(|c| c[0]).collect();
                let ys: Vec<i64> = set.iter().flatten().map(|c| c[1]).collect();
                (
                    xs.iter().min().copied(),
                    ys.iter().min().copied(),
                    xs.iter().max().copied(),
                    ys.iter().max().copied(),
                )
            };
            println!(
                "   {}{}: took out {} {:?}, laid {} {:?}, doors {:?}",
                if version.used { "*" } else { "" },
                version.plugin,
                removed.len(),
                bounds(&removed),
                added.len(),
                bounds(&added),
                version.doors
            );
            touched.push((version.plugin.clone(), removed, added));
        }
        for (index, (name, removed, _)) in touched.iter().enumerate() {
            for (other, other_removed, _) in touched.iter().skip(index + 1) {
                println!(
                    "   {name} and {other} took out {} of the same triangles",
                    removed.intersection(other_removed).count()
                );
            }
        }
    }
}

/// The plugin of paths made in memory for the two reference places taken
/// back, and read back as a patch does it (`paths_proof::read_back`): whether
/// every mesh is written as planned and the places are reached with it.
/// Nothing is written but into a folder of its own in the system's temporary
/// folder, removed again.
#[test]
#[ignore = "reads the real setup"]
fn taken_back_read_back() {
    use mallet_core::paths_between::PathFixChoice;
    let Some(options) = options() else {
        return;
    };
    let (Some(stables), Some(retreat)) = (
        probe_var("MALLET_PROBE_LOSER_STABLES"),
        probe_var("MALLET_PROBE_LOSER_RETREAT"),
    ) else {
        println!("MALLET_PROBE_LOSER_STABLES and MALLET_PROBE_LOSER_RETREAT are not set");
        return;
    };
    let choices = vec![
        PathFixChoice {
            navmesh: "skyrim.esm:0E0BCB".to_owned(),
            location: PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 42,
                y: -23,
            },
            loser: stables,
        },
        PathFixChoice {
            navmesh: "skyrim.esm:0F4C48".to_owned(),
            location: PathLocation::Exterior {
                world: "Tamriel".to_owned(),
                x: 19,
                y: -18,
            },
            loser: retreat,
        },
    ];
    let repairs = mallet_core::walkway_repair::PathRepairs {
        between: choices.clone(),
        ..mallet_core::walkway_repair::PathRepairs::default()
    };
    let own = format!("{}.esp", mallet_core::walkway_repair::PATHS_NAME);
    let own = own.as_str();
    let built = match crate::paths::paths_plugin(&options, &repairs, own, &[]) {
        Ok(built) => built,
        Err(error) => {
            println!("plugin not made: {error}");
            return;
        }
    };
    println!(
        "plugin: {} records {:?}, masters {:?}, refused {:?}, bytes {:?}",
        built.records.len(),
        built
            .records
            .iter()
            .map(|record| format!("{} from {}", record.navmesh, record.plugin))
            .collect::<Vec<_>>(),
        built.plugin.masters,
        built.refused,
        built.plugin.bytes.as_ref().map(Vec::len)
    );
    let Some(bytes) = &built.plugin.bytes else {
        return;
    };
    for proof in crate::paths_proof::read_back(&options, own, bytes, &built.planned, &choices) {
        println!("proof: {proof:?}");
    }
}
