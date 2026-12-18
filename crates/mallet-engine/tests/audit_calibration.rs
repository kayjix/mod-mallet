//! Calibration of the audit of the paths ("Mallet your world", concept v2,
//! section 4) against the game's own paths, read only: the audit
//! (`mallet_analysis::navmesh_audit`) is run over every cell of a worldspace
//! with the game's official plugins alone (Skyrim.esm and what ships with
//! it, no mod), and the numbers say how much of what the game itself made
//! the thresholds would flag. The game's paths must be flagged almost
//! nowhere (target: under 0.5 % of the cells).
//!
//! Nothing is written. Run it alone, in release mode:
//!
//! ```text
//! cargo test -p mallet-engine --release --test audit_calibration -- --ignored --nocapture
//! ```
//!
//! Environment: `AUDIT_WORLD` (worldspace, default `Tamriel`), `AUDIT_SPAN`
//! (cells each way from 0, default 60), `AUDIT_DEPTHS` (the thresholds for
//! "buried", comma separated, default `64,96,128,192,256`), `AUDIT_THREADS`
//! (default 8), `AUDIT_LIST` (how many flagged cells to list, default 40).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::pedantic,
    clippy::type_complexity,
    missing_docs,
    unreachable_pub,
    dead_code
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use mallet_analysis::navmesh_audit::{self, CellInput, Rules, Scene, anchors_of, exterior_key};
use mallet_analysis::walkways::{Hidden, Solids};
use mallet_core::facts::RecordId;
use mallet_core::facts::models::ModelMesh;
use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};
use mallet_core::facts::objects::{Bounds, Place, PlacedObject};
use mallet_game_bethesda::Game;
use mallet_game_bethesda::area::{AreaObject, AreaReader};
use mallet_game_bethesda::lod_library::LodLibrary;
use mallet_game_bethesda::walkways::Around;

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn placed_object(object: &AreaObject) -> Option<PlacedObject> {
    let place = Place::Exterior {
        worldspace: object.world.clone()?,
    };
    let whole = |value: f32| value.round() as i32;
    Some(PlacedObject {
        id: object.id.clone(),
        plugin: object.plugin.clone(),
        base: object.base.clone(),
        place,
        position: object.position.map(whole),
        rotation: object.rotation.map(|angle| whole(angle * 1000.0)),
        scale: whole(object.scale * 1000.0),
        persistent: false,
        large: false,
        moved: None,
    })
}

fn cell_of(x: f64, y: f64) -> (i32, i32) {
    ((x / 4096.0).floor() as i32, (y / 4096.0).floor() as i32)
}

struct Solid {
    object: PlacedObject,
    model: Option<String>,
    bounds: Option<Bounds>,
    kind: Option<mallet_core::facts::objects::BaseKind>,
    natural: bool,
}

struct Models {
    library: LodLibrary,
    cache: RwLock<HashMap<String, Option<Arc<ModelMesh>>>>,
}

impl Models {
    fn get(&self, path: &str) -> Option<Arc<ModelMesh>> {
        if let Some(found) = self.cache.read().unwrap().get(path) {
            return found.clone();
        }
        let mesh = self
            .library
            .read(path)
            .and_then(|bytes| mallet_game_bethesda::models::model_mesh(&bytes))
            .map(Arc::new);
        self.cache
            .write()
            .unwrap()
            .insert(path.to_owned(), mesh.clone());
        mesh
    }
}

/// What one cell gave, for one threshold.
#[derive(Default, Clone)]
struct Row {
    cell: (i32, i32),
    triangles: usize,
    buried: usize,
    /// Of the buried triangles at the lowest threshold, how many have the middle under the water of their cell, by depth (same order as the depths of the audit).
    wet: Vec<bool>,
    inside: usize,
    not_judged: usize,
    carried: u32,
    shallow: usize,
    flecks: u32,
    no_land: u32,
    islands: usize,
    small_islands: usize,
    left_when_game_alone: usize,
    solids: usize,
    unread: usize,
}

#[test]
#[ignore = "reads the real setup"]
fn calibrate() {
    let world: String = env("AUDIT_WORLD", "Tamriel".to_owned());
    let span: i32 = env("AUDIT_SPAN", 60);
    let threads: usize = env("AUDIT_THREADS", 8);
    let list: usize = env("AUDIT_LIST", 40);
    let depths: Vec<f64> = std::env::var("AUDIT_DEPTHS")
        .unwrap_or_else(|_| "64,96,128,192,256".to_owned())
        .split(',')
        .filter_map(|part| part.trim().parse().ok())
        .collect();

    // The setup, read only: the app's settings tell where the game is.
    let game = Game::default();
    let mut options = mallet_engine::default_settings_path()
        .and_then(|path| mallet_engine::load_settings(&path).ok())
        .map(|settings| settings.scan_options())
        .unwrap_or_default();
    let game_dir = options
        .game_dir
        .clone()
        .unwrap_or_else(|| mallet_game_bethesda::locate::game_dir(game).unwrap().0);
    options.game_dir = Some(game_dir.clone());
    // With `AUDIT_MODS` set the setup is read with its mods, for a few cells
    // (`AUDIT_ONLY`, as `x,y;x,y`); else the game alone.
    let with_mods = std::env::var("AUDIT_MODS").is_ok();
    let mut reader = AreaReader::open(game, &game_dir, options.local_dir.as_deref());
    if !with_mods {
        reader = reader.official_only();
    }
    let _ = reader.base(&RecordId::new("skyrim.esm", 0x3c));
    let nav = if with_mods {
        AreaReader::open(game, &game_dir, options.local_dir.as_deref())
    } else {
        reader.official_only()
    };

    // One read for the whole world.
    let started = Instant::now();
    let only: Vec<(i32, i32)> = std::env::var("AUDIT_ONLY")
        .unwrap_or_default()
        .split(';')
        .filter_map(|pair| {
            let (x, y) = pair.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect();
    let (centre, radius) = if only.is_empty() {
        ([0.0f32, 0.0], ((2 * span + 2) as f32) * 2048.0)
    } else {
        let w = only.iter().map(|c| c.0).min().unwrap() - 1;
        let e = only.iter().map(|c| c.0).max().unwrap() + 1;
        let s = only.iter().map(|c| c.1).min().unwrap() - 1;
        let n = only.iter().map(|c| c.1).max().unwrap() + 1;
        (
            [((w + e + 1) as f32) * 2048.0, ((s + n + 1) as f32) * 2048.0],
            ((e - w + 1).max(n - s + 1) as f32) * 2048.0 - 1.0,
        )
    };
    let placed = reader.objects(&world, centre, radius);
    let _land = reader.land(&world, centre, radius);
    let mut around = Around::default();
    let cells = around.worlds.entry(world.clone()).or_default();
    if only.is_empty() {
        for x in -span..=span {
            for y in -span..=span {
                cells.insert((x, y));
            }
        }
    } else {
        cells.extend(only.iter().copied());
    }
    let (near, destinations) = nav.navmeshes_with_destinations(&around);
    println!(
        "read {} objects, {} navmesh versions, {} land cells, {} destinations in {:.1} s",
        placed.len(),
        near.navmeshes.len(),
        near.ground.len(),
        destinations.len(),
        started.elapsed().as_secs_f64()
    );

    // The solid objects, by cell.
    let mut solids: BTreeMap<(i32, i32), Vec<Solid>> = BTreeMap::new();
    for object in &placed {
        let Some(base) = reader.base(&object.base).cloned() else {
            continue;
        };
        // Effects (mist, splashes, rapids) are drawn, not bumped into.
        if base.passable || navmesh_audit::is_drawn_only(&base.model) {
            continue;
        }
        let Some(po) = placed_object(object) else {
            continue;
        };
        solids
            .entry(cell_of(
                f64::from(object.position[0]),
                f64::from(object.position[1]),
            ))
            .or_default()
            .push(Solid {
                object: po,
                model: (!base.model.is_empty()).then(|| base.model.clone()),
                bounds: base.bounds,
                kind: base.kind,
                natural: !base.model.is_empty()
                    && (mallet_game_bethesda::objects::model_is_natural(&base.model)
                        || (env("AUDIT_RUIN", true) && navmesh_audit::is_ruin_shell(&base.model))),
            });
    }
    drop(placed);
    let models = Models {
        library: LodLibrary::with_prefixes(game, &game_dir, None, &["meshes/".to_owned()]),
        cache: RwLock::new(HashMap::new()),
    };

    // The worldspace asked for: the one most meshes lie in.
    let mut by_place: HashMap<&Place, usize> = HashMap::new();
    for shape in near.navmeshes.iter().filter(|shape| shape.used) {
        *by_place.entry(&shape.place).or_default() += 1;
    }
    let place = by_place
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(place, _)| place.clone())
        .expect("meshes");
    // How many models could be read.
    {
        let mut placements: BTreeMap<String, usize> = BTreeMap::new();
        for solid in solids.values().flatten() {
            if let Some(model) = &solid.model {
                *placements.entry(model.clone()).or_default() += 1;
            }
        }
        let (mut read, mut collision) = (0usize, 0usize);
        let mut unread: Vec<(usize, String)> = Vec::new();
        for (model, count) in &placements {
            match models.get(model) {
                Some(mesh) => {
                    read += 1;
                    collision += usize::from(mesh.collision.is_some());
                }
                None => unread.push((*count, model.clone())),
            }
        }
        unread.sort_by(|a, b| b.cmp(a));
        println!(
            "models of solid objects: {} distinct, {read} read ({collision} with collision), {} not read, {} placements of those",
            placements.len(),
            unread.len(),
            unread.iter().map(|u| u.0).sum::<usize>()
        );
        for (count, model) in unread.iter().take(12) {
            println!("  not read: {model} ({count} placed)");
        }
    }
    // The cells with a navigation mesh in the version the game uses.
    let mut shapes: BTreeMap<(i32, i32), Vec<&NavmeshShape>> = BTreeMap::new();
    for shape in near
        .navmeshes
        .iter()
        .filter(|shape| shape.used && shape.place == place)
    {
        if shape.vertices.is_empty() {
            continue;
        }
        let n = shape.vertices.len() as f64;
        let (sx, sy) = shape.vertices.iter().fold((0.0, 0.0), |(sx, sy), v| {
            (sx + f64::from(v[0]), sy + f64::from(v[1]))
        });
        shapes
            .entry(cell_of(sx / n, sy / n))
            .or_default()
            .push(shape);
    }
    let Place::Exterior { worldspace } = &place else {
        panic!("an outside place")
    };
    let ground: HashMap<(i32, i32), &GroundCell> = near
        .ground
        .iter()
        .filter(|g| &g.worldspace == worldspace)
        .map(|g| ((g.x, g.y), g))
        .collect();
    let anchors_all = anchors_of(&destinations, &place);
    println!(
        "{} cells with paths, {} anchors, {} thresholds {:?}",
        shapes.len(),
        anchors_all.len(),
        depths.len(),
        depths
    );

    // Tiles of TILE x TILE cells with a halo of one cell: a scene is built
    // once for each tile and its cells are audited against it.
    let tile: i32 = env("AUDIT_TILE", 4);
    let tiles: BTreeSet<(i32, i32)> = shapes
        .keys()
        .map(|(x, y)| (x.div_euclid(tile), y.div_euclid(tile)))
        .collect();
    let tiles: Vec<(i32, i32)> = tiles.into_iter().collect();
    let show: usize = env("AUDIT_SHOW_INSIDE", 30);
    let shown = AtomicUsize::new(0);
    let kinds_inside: Mutex<BTreeMap<String, (usize, BTreeSet<(i32, i32)>)>> =
        Mutex::new(BTreeMap::new());
    let next = AtomicUsize::new(0);
    let audit_us = AtomicUsize::new(0);
    let prep_us = AtomicUsize::new(0);
    let rows: Mutex<Vec<(usize, Row)>> = Mutex::new(Vec::new());
    let details: Mutex<BTreeMap<(i32, i32), String>> = Mutex::new(BTreeMap::new());
    let started = Instant::now();
    let lowest = depths.iter().copied().fold(f64::MAX, f64::min);
    let inside_points: usize = env("AUDIT_INSIDE_POINTS", Rules::default().inside_points);
    let rules = Rules {
        buried_below: lowest,
        inside_points,
        fleck_most_triangles: env("AUDIT_FLECK", Rules::default().fleck_most_triangles),
        relief_share: env("AUDIT_RELIEF", Rules::default().relief_share),
        ..Rules::default()
    };
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let slot = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(tx, ty)) = tiles.get(slot) else {
                        break;
                    };
                    let t0 = Instant::now();
                    let (west, south) = (tx * tile, ty * tile);
                    let (east, north) = (west + tile - 1, south + tile - 1);
                    let tile_ground: Vec<GroundCell> = (west - 1..=east + 1)
                        .flat_map(|x| (south - 1..=north + 1).map(move |y| (x, y)))
                        .filter_map(|c| ground.get(&c).map(|g| (*g).clone()))
                        .collect();
                    let mut prepared: Vec<(&Solid, Option<Arc<ModelMesh>>)> = Vec::new();
                    for x in west - 1..=east + 1 {
                        for y in south - 1..=north + 1 {
                            for solid in solids.get(&(x, y)).into_iter().flatten() {
                                let mesh = solid.model.as_ref().and_then(|m| models.get(m));
                                prepared.push((solid, mesh));
                            }
                        }
                    }
                    let hidden: Vec<Hidden<'_>> = prepared
                        .iter()
                        .map(|(solid, mesh)| Hidden {
                            object: &solid.object,
                            mesh: mesh.as_deref(),
                            bounds: solid.bounds.as_ref(),
                            kind: solid.kind,
                        })
                        .collect();
                    let unread = hidden
                        .iter()
                        .filter(|h| h.mesh.is_none() && h.bounds.is_some())
                        .count();
                    let natural_ids: std::collections::HashSet<&RecordId> = prepared
                        .iter()
                        .filter(|(solid, _)| solid.natural)
                        .map(|(solid, _)| &solid.object.id)
                        .collect();
                    let scene = Scene::new(
                        &place,
                        &tile_ground,
                        &hidden,
                        &|h| natural_ids.contains(&h.object.id),
                        &rules,
                    );
                    let t1 = Instant::now();
                    prep_us.fetch_add((t1 - t0).as_micros() as usize, Ordering::Relaxed);
                    for cx in west..=east {
                        for cy in south..=north {
                            let Some(cell_shapes) = shapes.get(&(cx, cy)) else {
                                continue;
                            };
                            let meshes: Vec<NavmeshShape> =
                                cell_shapes.iter().map(|s| (*s).clone()).collect();
                            let anchors: Vec<_> = anchors_all
                                .iter()
                                .filter(|a| {
                                    let (ax, ay) =
                                        cell_of(f64::from(a.position[0]), f64::from(a.position[1]));
                                    (ax - cx).abs() <= 1 && (ay - cy).abs() <= 1
                                })
                                .copied()
                                .collect();
                            let started = Instant::now();
                            let audit = navmesh_audit::audit_cell(
                                &scene,
                                &CellInput {
                                    meshes: &meshes,
                                    official: None,
                                    anchors: &anchors,
                                },
                            );
                            audit_us.fetch_add(
                                started.elapsed().as_micros() as usize,
                                Ordering::Relaxed,
                            );
                            if let Ok(only) = std::env::var("AUDIT_CELL")
                                && only == format!("{cx},{cy}")
                            {
                                for mesh in &audit.meshes {
                                    let shape = &meshes[mesh.mesh];
                                    for (k, &number) in mesh.buried.iter().take(12).enumerate() {
                                        let t = shape.triangles[number as usize];
                                        let v = t.map(|i| shape.vertices[i as usize]);
                                        let lands = v.map(|p| {
                                            tile_ground
                                                .iter()
                                                .find(|g| g.x == cx && g.y == cy)
                                                .map(|g| {
                                                    let (fx, fy) = (
                                                        ((f64::from(p[0]) - f64::from(cx) * 4096.0) / 128.0).round() as usize,
                                                        ((f64::from(p[1]) - f64::from(cy) * 4096.0) / 128.0).round() as usize,
                                                    );
                                                    g.heights.get(fy.min(32) * 33 + fx.min(32)).copied()
                                                })
                                        });
                                        println!(
                                            "  BURIED mesh {} triangle {number} depth {} corners {v:?} nearest land {lands:?}",
                                            mesh.mesh, mesh.buried_depths[k]
                                        );
                                    }
                                }
                            }
                            // What the triangles inside objects lie in.
                            for mesh in &audit.meshes {
                                for &number in &mesh.inside {
                                    let shape = &meshes[mesh.mesh];
                                    let t = shape.triangles[number as usize];
                                    let corners = t.map(|i| {
                                        let v = shape.vertices[i as usize];
                                        [f64::from(v[0]), f64::from(v[1]), f64::from(v[2])]
                                    });
                                    let names: Vec<String> = hidden
                                        .iter()
                                        .zip(&prepared)
                                        .filter(|(h, _)| {
                                            Solids::of(std::slice::from_ref(*h))
                                                .hold_triangle(corners)
                                        })
                                        .map(|(_, (solid, _))| {
                                            solid.model.clone().unwrap_or_default()
                                        })
                                        .collect();
                                    {
                                        let mut kinds = kinds_inside.lock().unwrap();
                                        for name in &names {
                                            let key: Vec<&str> = name.split('/').skip(1).take(2).collect();
                                            let entry = kinds.entry(key.join("/")).or_default();
                                            entry.0 += 1;
                                            entry.1.insert((cx, cy));
                                        }
                                    }
                                    if shown.fetch_add(1, Ordering::Relaxed) < show {
                                        println!(
                                            "  INSIDE {} triangle {number} at {:?}: {names:?}",
                                            exterior_key(&world, cx, cy),
                                            corners[0].map(|c| c as i32)
                                        );
                                    }
                                }
                            }
                            let water = tile_ground
                                .iter()
                                .find(|g| g.x == cx && g.y == cy)
                                .and_then(|g| g.water);
                            let wet: Vec<bool> = audit
                                .meshes
                                .iter()
                                .flat_map(|m| {
                                    let shape = &meshes[m.mesh];
                                    m.buried.iter().map(move |&number| {
                                        let t = shape.triangles[number as usize];
                                        let z: f64 = t
                                            .iter()
                                            .map(|i| f64::from(shape.vertices[*i as usize][2]))
                                            .sum::<f64>()
                                            / 3.0;
                                        water.is_some_and(|w| z < f64::from(w))
                                    })
                                })
                                .collect();
                            let depths_of: Vec<i32> = audit
                                .meshes
                                .iter()
                                .flat_map(|m| m.buried_depths.iter().copied())
                                .collect();
                            if audit.buried() + audit.inside() > 0 {
                                // What kind of flagged cell this is: how much of each mesh is
                                // buried, where a buried piece meets a healthy one (a border:
                                // damage in the making), how deep, and what the cell is near.
                                let mut text = String::new();
                                for mesh in &audit.meshes {
                                    if mesh.buried.is_empty() {
                                        continue;
                                    }
                                    let shape = &meshes[mesh.mesh];
                                    let buried: BTreeSet<u32> = mesh.buried.iter().copied().collect();
                                    let border = mesh
                                        .buried
                                        .iter()
                                        .filter(|number| {
                                            shape.edges.get(**number as usize).is_some_and(|edges| {
                                                edges.iter().any(|edge| match edge {
                                                    mallet_core::facts::navmeshes::Beyond::Triangle(o) => !buried.contains(o),
                                                    mallet_core::facts::navmeshes::Beyond::Link { .. } => true,
                                                    mallet_core::facts::navmeshes::Beyond::Nothing => false,
                                                })
                                            })
                                        })
                                        .count();
                                    let mut d = mesh.buried_depths.clone();
                                    d.sort_unstable();
                                    let doors = shape.doors.len();
                                    text.push_str(&format!(
                                        " [mesh {} of {} tris: {} buried, border {border}, depth {}/{}/{}, doors {doors}, carried {}]",
                                        shape.id, shape.triangles.len(), d.len(),
                                        d.first().unwrap_or(&0), d.get(d.len() / 2).unwrap_or(&0), d.last().unwrap_or(&0), mesh.carried
                                    ));
                                }
                                details.lock().unwrap().insert((cx, cy), text);
                            }
                            for (which, depth) in depths.iter().enumerate() {
                                let row = Row {
                                    cell: (cx, cy),
                                    triangles: audit.triangles(),
                                    wet: depths_of
                                        .iter()
                                        .zip(&wet)
                                        .filter(|(d, _)| f64::from(**d) > *depth)
                                        .map(|(_, w)| *w)
                                        .collect(),
                                    buried: depths_of
                                        .iter()
                                        .filter(|d| f64::from(**d) > *depth)
                                        .count(),
                                    inside: audit.inside(),
                                    not_judged: audit.not_judged(),
                                    carried: audit.meshes.iter().map(|m| m.carried).sum(),
                                    shallow: audit.shallow(),
                                    flecks: audit.meshes.iter().map(|m| m.flecks).sum(),
                                    no_land: audit.meshes.iter().map(|m| m.no_land).sum(),
                                    islands: audit.islands.len(),
                                    small_islands: audit.small_islands(),
                                    left_when_game_alone: {
                                        // A check of the matching only, 0 by construction: the
                                        // game's audit is compared with itself, so every flagged
                                        // triangle matches. It says nothing about the rules'
                                        // false positives; the raw count above does.
                                        let own = audit.without_inherited(&meshes, &meshes, &audit);
                                        own.buried() + own.inside()
                                    },
                                    solids: hidden.len(),
                                    unread,
                                };
                                rows.lock().unwrap().push((which, row));
                            }
                        }
                    }
                }
            });
        }
    });
    println!("audited in {:.1} s", started.elapsed().as_secs_f64());
    if std::env::var("AUDIT_DETAIL").is_ok() {
        for (cell, text) in details.lock().unwrap().iter() {
            println!("  DETAIL {}:{text}", exterior_key(&world, cell.0, cell.1));
        }
    }
    for (kind, (triangles, cells)) in kinds_inside.lock().unwrap().iter() {
        println!(
            "  INSIDE KIND {kind}: {triangles} triangle-hits in {} cells",
            cells.len()
        );
    }
    println!(
        "  cpu: preparing (models, slicing) {:.1} s, auditing {:.1} s",
        prep_us.load(Ordering::Relaxed) as f64 / 1e6,
        audit_us.load(Ordering::Relaxed) as f64 / 1e6
    );

    let rows = rows.into_inner().unwrap();
    for (which, depth) in depths.iter().enumerate() {
        let mine: Vec<&Row> = rows.iter().filter(|r| r.0 == which).map(|r| &r.1).collect();
        let total_cells = mine.len();
        let flagged: Vec<&&Row> = mine.iter().filter(|r| r.buried + r.inside > 0).collect();
        let buried_cells = mine.iter().filter(|r| r.buried > 0).count();
        let inside_cells = mine.iter().filter(|r| r.inside > 0).count();
        let triangles: usize = mine.iter().map(|r| r.triangles).sum();
        let buried: usize = mine.iter().map(|r| r.buried).sum();
        let wet: usize = mine
            .iter()
            .map(|r| r.wet.iter().filter(|w| **w).count())
            .sum();
        let dry_cells = mine
            .iter()
            .filter(|r| r.wet.iter().any(|w| !*w) || r.inside > 0)
            .count();
        println!(
            "  of the buried triangles {wet} lie under the water of their cell; cells flagged when those are left out: {dry_cells}"
        );
        let inside: usize = mine.iter().map(|r| r.inside).sum();
        if which == 0 {
            let left = mine.iter().filter(|r| r.left_when_game_alone > 0).count();
            println!(
                "  MATCHING CHECK, 0 BY CONSTRUCTION (without_inherited of the game against itself, not a false-positive rate): {left} of {total_cells} cells flagged, {} triangles left",
                mine.iter().map(|r| r.left_when_game_alone).sum::<usize>()
            );
        }
        println!(
            "THRESHOLD {depth:>5.0}: {total_cells} cells, {triangles} triangles; flagged cells {} ({:.2} %): buried in {buried_cells} cells ({buried} triangles, {:.3} %), inside objects in {inside_cells} cells ({inside} triangles, {:.3} %)",
            flagged.len(),
            100.0 * flagged.len() as f64 / total_cells.max(1) as f64,
            100.0 * buried as f64 / triangles.max(1) as f64,
            100.0 * inside as f64 / triangles.max(1) as f64,
        );
        if which == 0 {
            let not_judged: usize = mine.iter().map(|r| r.not_judged).sum();
            let carried: u32 = mine.iter().map(|r| r.carried).sum();
            let shallow: usize = mine.iter().map(|r| r.shallow).sum();
            let no_land: u32 = mine.iter().map(|r| r.no_land).sum();
            let flecks: u32 = mine.iter().map(|r| r.flecks).sum();
            println!("  not called damage: flecks {flecks} triangles");
            let islands: usize = mine.iter().map(|r| r.islands).sum();
            let small: usize = mine.iter().map(|r| r.small_islands).sum();
            let island_cells = mine.iter().filter(|r| r.small_islands > 0).count();
            println!(
                "  other counts: not judged {not_judged} triangles ({:.2} %), carried {carried}, shallow (16..{depth}) {shallow} ({:.2} %), no land {no_land}, islands {islands} (small {small}, in {island_cells} cells)",
                100.0 * not_judged as f64 / triangles.max(1) as f64,
                100.0 * shallow as f64 / triangles.max(1) as f64,
            );
            let mut worst: Vec<&&Row> = flagged.clone();
            worst.sort_by_key(|r| std::cmp::Reverse(r.buried + r.inside));
            for row in worst.iter().take(list) {
                println!(
                    "  {}: {} triangles, buried {}, inside {}, not judged {}, carried {}",
                    exterior_key(&world, row.cell.0, row.cell.1),
                    row.triangles,
                    row.buried,
                    row.inside,
                    row.not_judged,
                    row.carried
                );
            }
        } else {
            let in_order: BTreeSet<(i32, i32)> = flagged.iter().map(|r| r.cell).collect();
            println!("  flagged cells: {}", in_order.len());
        }
    }
}
