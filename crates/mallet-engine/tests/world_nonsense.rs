//! Survey of the real setup for nonsense in the paths, read only (2026-12-19,
//! "Mallet your world", nonsense meshes). Ignored: it reads this machine's
//! game and writes nothing.
//!
//! ```text
//! SURVEY_WORLD=Tamriel cargo test -p mallet-engine --release --test world_nonsense -- --ignored --nocapture survey_heights
//! ```

#![allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::indexing_slicing,
    clippy::pedantic,
    missing_docs
)]

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mallet_core::facts::navmeshes::{Beyond, GroundCell, NavmeshShape};
use mallet_engine::world::setup::SetupReader;
use mallet_engine::world::snapshot::{Cell, PlaceKey, WorldSnapshot};
use mallet_engine::world::source::{CellChoice, WorldReader, WorldScope};

fn options() -> mallet_engine::ScanOptions {
    mallet_engine::default_settings_path()
        .and_then(|path| mallet_engine::load_settings(&path).ok())
        .map_or_else(Default::default, |settings| settings.scan_options())
}

fn world_name() -> String {
    std::env::var("SURVEY_WORLD").unwrap_or_else(|_| "Tamriel".to_owned())
}

fn read_world(name: &str) -> WorldSnapshot {
    let mut reader = SetupReader::new(&options()).unwrap();
    let mut scope = WorldScope::default();
    scope
        .places
        .insert(PlaceKey::World(name.to_owned()), CellChoice::WithNavmesh);
    let started = std::time::Instant::now();
    let snapshot = reader.read(&scope);
    println!("read {name} in {:?}", started.elapsed());
    snapshot
}

struct Land<'a> {
    cells: HashMap<Cell, &'a GroundCell>,
}

impl<'a> Land<'a> {
    fn new(snapshot: &'a WorldSnapshot, place: &PlaceKey) -> Self {
        let mut cells = HashMap::new();
        if let Some(data) = snapshot.places.get(place) {
            for (cell, cell_data) in &data.cells {
                if let Some(ground) = &cell_data.ground {
                    cells.insert(*cell, ground);
                }
            }
        }
        Self { cells }
    }

    /// The land and the water at x, y.
    fn at(&self, x: f64, y: f64) -> Option<(f64, Option<f64>)> {
        let (cx, cy) = ((x / 4096.0).floor(), (y / 4096.0).floor());
        let cell = self.cells.get(&(cx as i32, cy as i32))?;
        if cell.heights.len() != 33 * 33 {
            return None;
        }
        let local = |v: f64, c: f64| ((v - c * 4096.0) / 128.0).clamp(0.0, 32.0);
        let (fx, fy) = (local(x, cx), local(y, cy));
        let (ix, iy) = ((fx.floor() as usize).min(31), (fy.floor() as usize).min(31));
        let (tx, ty) = (fx - ix as f64, fy - iy as f64);
        let p = |px: usize, py: usize| f64::from(cell.heights[py * 33 + px]);
        let south = p(ix, iy) * (1.0 - tx) + p(ix + 1, iy) * tx;
        let north = p(ix, iy + 1) * (1.0 - tx) + p(ix + 1, iy + 1) * tx;
        Some((south * (1.0 - ty) + north * ty, cell.water.map(f64::from)))
    }
}

fn middle(shape: &NavmeshShape, tri: [u32; 3]) -> Option<[[f64; 3]; 4]> {
    let c = |i: u32| shape.vertices.get(i as usize).map(|v| v.map(f64::from));
    let (a, b, d) = (c(tri[0])?, c(tri[1])?, c(tri[2])?);
    let m = [
        (a[0] + b[0] + d[0]) / 3.0,
        (a[1] + b[1] + d[1]) / 3.0,
        (a[2] + b[2] + d[2]) / 3.0,
    ];
    Some([a, b, d, m])
}

type Node = (usize, u32);

#[test]
#[ignore = "reads the real setup"]
fn survey_heights() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let land = Land::new(&snapshot, &place);
    let Some(data) = snapshot.places.get(&place) else {
        println!("no such world");
        return;
    };
    // All used meshes.
    let mut shapes: Vec<(&NavmeshShape, Cell)> = Vec::new();
    for (cell, cell_data) in &data.cells {
        for shape in cell_data.navmeshes.iter().filter(|s| s.used) {
            shapes.push((shape, *cell));
        }
    }
    println!("{} used meshes", shapes.len());
    let by_id: HashMap<_, usize> = shapes
        .iter()
        .enumerate()
        .map(|(at, (shape, _))| (shape.id.clone(), at))
        .collect();
    // Height above the ground per triangle: the smallest of the four points.
    let mut above: Vec<Vec<Option<f64>>> = Vec::new();
    let mut total = 0usize;
    for (shape, _) in &shapes {
        let mut row = Vec::new();
        for tri in &shape.triangles {
            total += 1;
            let value = middle(shape, *tri).and_then(|points| {
                let mut least = f64::MAX;
                for p in points {
                    let (ground, water) = land.at(p[0], p[1])?;
                    let floor = water.map_or(ground, |w| w.max(ground));
                    least = least.min(p[2] - floor);
                }
                Some(least)
            });
            row.push(value);
        }
        above.push(row);
    }
    println!("{total} triangles");
    let limits = [100.0, 200.0, 300.0, 500.0, 1000.0, 2000.0];
    for limit in limits {
        let count: usize = above
            .iter()
            .flatten()
            .filter(|v| v.is_some_and(|v| v > limit))
            .count();
        println!("  triangles more than {limit} above the ground: {count}");
    }
    // Components over all meshes.
    let mut parent: HashMap<Node, Node> = HashMap::new();
    fn find(parent: &mut HashMap<Node, Node>, n: Node) -> Node {
        let mut root = n;
        while let Some(&next) = parent.get(&root) {
            if next == root {
                break;
            }
            root = next;
        }
        parent.insert(n, root);
        root
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for i in 0..shape.triangles.len() as u32 {
            parent.insert((at, i), (at, i));
        }
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for (i, edges) in shape.edges.iter().enumerate() {
            for beyond in edges {
                let other = match beyond {
                    Beyond::Nothing => continue,
                    Beyond::Triangle(t) => (at, *t),
                    Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                        Some(o) => (*o, *triangle),
                        None => continue,
                    },
                };
                if !parent.contains_key(&other) {
                    continue;
                }
                let (a, b) = (find(&mut parent, (at, i as u32)), find(&mut parent, other));
                if a != b {
                    parent.insert(a, b);
                }
            }
        }
    }
    let mut comps: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    let keys: Vec<Node> = parent.keys().copied().collect();
    for n in keys {
        let r = find(&mut parent, n);
        comps.entry(r).or_default().push(n);
    }
    println!("{} components", comps.len());
    let hmin: f64 = std::env::var("SURVEY_MIN_ABOVE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(150.0);
    let mut rows = Vec::new();
    for (_, nodes) in &comps {
        let vals: Vec<Option<f64>> = nodes.iter().map(|(m, t)| above[*m][*t as usize]).collect();
        if vals.iter().any(Option::is_none) {
            continue;
        }
        let low = vals.iter().flatten().copied().fold(f64::MAX, f64::min);
        let high = vals.iter().flatten().copied().fold(f64::MIN, f64::max);
        if low <= hmin {
            continue;
        }
        let meshes: BTreeSet<usize> = nodes.iter().map(|n| n.0).collect();
        let doors: usize = meshes
            .iter()
            .map(|m| {
                shapes[*m]
                    .0
                    .doors
                    .iter()
                    .filter(|(t, _)| nodes.contains(&(*m, *t)))
                    .count()
            })
            .sum();
        let plugins: BTreeSet<&str> = meshes
            .iter()
            .map(|m| shapes[*m].0.plugin.as_str())
            .collect();
        let cells: BTreeSet<Cell> = meshes.iter().map(|m| shapes[*m].1).collect();
        let ids: Vec<String> = meshes
            .iter()
            .map(|m| format!("{}", shapes[*m].0.id))
            .collect();
        rows.push((nodes.len(), low, high, doors, plugins, cells, ids));
    }
    if let Ok(area) = std::env::var("SURVEY_AREA") {
        let v: Vec<i32> = area
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        rows.retain(|r| {
            r.5.iter()
                .any(|c| c.0 >= v[0] && c.1 >= v[1] && c.0 <= v[2] && c.1 <= v[3])
        });
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    println!(
        "{} components entirely more than {hmin} above the ground:",
        rows.len()
    );
    for (n, low, high, doors, plugins, cells, ids) in rows.iter().take(400) {
        println!(
            "  {n} tri, above {low:.0}..{high:.0}, doors {doors}, plugins {plugins:?}, cells {:?}, meshes {:?}",
            cells.iter().take(4).collect::<Vec<_>>(),
            ids.iter().take(3).collect::<Vec<_>>()
        );
    }
}

#[test]
#[ignore = "reads the real setup"]
fn debug_cell() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let land = Land::new(&snapshot, &place);
    let cells: Vec<Cell> = std::env::var("SURVEY_CELLS")
        .unwrap_or_else(|_| "27,26".to_owned())
        .split(';')
        .filter_map(|c| {
            let (x, y) = c.split_once(',')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect();
    let data = snapshot.places.get(&place).unwrap();
    for cell in cells {
        let Some(cd) = data.cells.get(&cell) else {
            println!("{cell:?}: no data");
            continue;
        };
        match &cd.ground {
            Some(g) => {
                let lo = g.heights.iter().min().unwrap();
                let hi = g.heights.iter().max().unwrap();
                println!(
                    "{cell:?}: land {lo}..{hi}, water {:?}, objects {}",
                    g.water,
                    cd.objects.len()
                );
            }
            None => println!("{cell:?}: no ground"),
        }
        for shape in cd.navmeshes.iter().filter(|s| s.used) {
            let zs: Vec<i32> = shape.vertices.iter().map(|v| v[2]).collect();
            let m = shape.vertices.first().unwrap();
            println!(
                "  {} {} {:?} {:?} tri {} z {}..{} first vertex {:?} land there {:?}",
                shape.id,
                shape.plugin,
                shape.place_name,
                shape.place,
                shape.triangles.len(),
                zs.iter().min().unwrap(),
                zs.iter().max().unwrap(),
                m,
                land.at(f64::from(m[0]), f64::from(m[1]))
            );
        }
    }
}

#[test]
#[ignore = "reads the real setup"]
fn survey_floating() {
    use std::sync::Arc;

    use mallet_analysis::navmesh_audit::Rules;
    use mallet_engine::world::audited::AuditDetector;
    use mallet_engine::world::detect::TriangleClass;
    use mallet_engine::world::pool::{Control, Cores};
    use mallet_engine::world::run::{WorldRequest, WorldServices, run_world};

    let name = world_name();
    let mut rules = Rules::default();
    if let Some(value) = std::env::var("SURVEY_FLOAT")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        rules.floating_above = value;
    }
    let (reader, models) = SetupReader::for_options(&options()).unwrap();
    let services = WorldServices {
        reader: Box::new(reader),
        models,
        detector: if std::env::var("SURVEY_RAW").is_ok() {
            Arc::new(Raw(AuditDetector::with_rules(rules)))
        } else {
            Arc::new(AuditDetector::with_rules(rules))
        },
        cache: None,
    };
    let mut scope = WorldScope::default();
    scope
        .places
        .insert(PlaceKey::World(name.clone()), CellChoice::WithNavmesh);
    let mut request = WorldRequest::new(scope);
    request.cores = Cores::Exact(8);
    let started = std::time::Instant::now();
    let outcome = run_world(services, &request, &Arc::new(Control::new()), None);
    println!("run {:?} in {:?}", outcome.summary, started.elapsed());
    let place = PlaceKey::World(name.clone());
    {
        let mut totals: BTreeMap<String, (usize, u32)> = BTreeMap::new();
        let mut flagged = 0usize;
        let mut inherited = 0u32;
        for ((key, _), detection) in &outcome.results {
            if *key != place {
                continue;
            }
            if detection.flagged() {
                flagged += 1;
            }
            inherited += detection.inherited;
            for hit in &detection.hits {
                let entry = totals.entry(format!("{:?}", hit.class)).or_default();
                entry.0 += 1;
                entry.1 += hit.count;
            }
        }
        println!("flagged cells {flagged}, inherited triangles {inherited}");
        for (class, (cells, triangles)) in &totals {
            println!("  class {class}: {cells} cells, {triangles} triangles");
        }
    }
    // (mesh id, plugin) -> floating triangles
    let mut floating: HashMap<(String, String), BTreeSet<u32>> = HashMap::new();
    let mut cells_with = 0;
    for ((key, cell), detection) in &outcome.results {
        if *key != place {
            continue;
        }
        let Some(hit) = detection
            .hits
            .iter()
            .find(|h| h.class == TriangleClass::Floating)
        else {
            continue;
        };
        cells_with += 1;
        println!(
            "  cell {cell:?}: {}",
            hit.meshes
                .iter()
                .map(|m| format!("{}[{}]x{}", m.navmesh, m.plugin, m.triangles.len()))
                .collect::<Vec<_>>()
                .join(", ")
        );
        for mesh in &hit.meshes {
            floating
                .entry((mesh.navmesh.clone(), mesh.plugin.clone()))
                .or_default()
                .extend(mesh.triangles.iter().copied());
        }
    }
    let total: usize = floating.values().map(BTreeSet::len).sum();
    println!(
        "{cells_with} cells with floating triangles, {total} triangles in {} meshes",
        floating.len()
    );

    let snapshot = read_world(&name);
    let land = Land::new(&snapshot, &place);
    let data = snapshot.places.get(&place).unwrap();
    let mut shapes: Vec<(&NavmeshShape, Cell)> = Vec::new();
    for (cell, cell_data) in &data.cells {
        for shape in cell_data.navmeshes.iter().filter(|s| s.used) {
            shapes.push((shape, *cell));
        }
    }
    let by_id: HashMap<_, usize> = shapes
        .iter()
        .enumerate()
        .map(|(at, (shape, _))| (shape.id.clone(), at))
        .collect();
    let is_floating = |at: usize, t: u32| -> bool {
        let shape = shapes[at].0;
        floating
            .get(&(shape.id.to_string(), shape.plugin.to_lowercase()))
            .is_some_and(|s| s.contains(&t))
    };
    let mut parent: HashMap<Node, Node> = HashMap::new();
    fn find(parent: &mut HashMap<Node, Node>, n: Node) -> Node {
        let mut root = n;
        while let Some(&next) = parent.get(&root) {
            if next == root {
                break;
            }
            root = next;
        }
        parent.insert(n, root);
        root
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for i in 0..shape.triangles.len() as u32 {
            parent.insert((at, i), (at, i));
        }
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for (i, edges) in shape.edges.iter().enumerate() {
            for beyond in edges {
                let other = match beyond {
                    Beyond::Nothing => continue,
                    Beyond::Triangle(t) => (at, *t),
                    Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                        Some(o) => (*o, *triangle),
                        None => continue,
                    },
                };
                if !parent.contains_key(&other) {
                    continue;
                }
                let (a, b) = (find(&mut parent, (at, i as u32)), find(&mut parent, other));
                if a != b {
                    parent.insert(a, b);
                }
            }
        }
    }
    let mut comps: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    let keys: Vec<Node> = parent.keys().copied().collect();
    for n in keys {
        let r = find(&mut parent, n);
        comps.entry(r).or_default().push(n);
    }
    // Destinations and anchors by cell for "what hangs on it".
    let mut rows = Vec::new();
    let mut mixed = 0usize;
    for (_, nodes) in &comps {
        let floats = nodes.iter().filter(|(m, t)| is_floating(*m, *t)).count();
        if floats == 0 {
            continue;
        }
        if floats != nodes.len() {
            mixed += 1;
            continue;
        }
        let meshes: BTreeSet<usize> = nodes.iter().map(|n| n.0).collect();
        let doors: usize = meshes
            .iter()
            .map(|m| {
                shapes[*m]
                    .0
                    .doors
                    .iter()
                    .filter(|(t, _)| nodes.contains(&(*m, *t)))
                    .count()
            })
            .sum();
        let mut low = f64::MAX;
        let mut high = f64::MIN;
        let mut centre = [0.0f64; 3];
        let mut count: f64 = 0.0;
        for (m, t) in nodes {
            let shape = shapes[*m].0;
            if let Some(points) = middle(shape, shape.triangles[*t as usize]) {
                let p = points[3];
                if let Some((ground, water)) = land.at(p[0], p[1]) {
                    let floor = water.map_or(ground, |w| w.max(ground));
                    low = low.min(p[2] - floor);
                    high = high.max(p[2] - floor);
                }
                for i in 0..3 {
                    centre[i] += p[i];
                }
                count += 1.0;
            }
        }
        for c in &mut centre {
            *c /= count.max(1.0);
        }
        // Things that hang on it within 512 units, seen from above.
        let mut things = 0usize;
        for (cell, cd) in &data.cells {
            if (f64::from(cell.0) * 4096.0 - centre[0]).abs() > 8192.0
                || (f64::from(cell.1) * 4096.0 - centre[1]).abs() > 8192.0
            {
                continue;
            }
            things += cd
                .destinations
                .iter()
                .filter(|d| {
                    (f64::from(d.position[0]) - centre[0])
                        .hypot(f64::from(d.position[1]) - centre[1])
                        < 600.0
                        && (f64::from(d.position[2]) - centre[2]).abs() < 600.0
                })
                .count();
            things += cd
                .anchors
                .iter()
                .filter(|d| {
                    (f64::from(d.position[0]) - centre[0])
                        .hypot(f64::from(d.position[1]) - centre[1])
                        < 600.0
                        && (f64::from(d.position[2]) - centre[2]).abs() < 600.0
                })
                .count();
        }
        let plugins: BTreeSet<&str> = meshes
            .iter()
            .map(|m| shapes[*m].0.plugin.as_str())
            .collect();
        let ids: Vec<String> = meshes.iter().map(|m| shapes[*m].0.id.to_string()).collect();
        let cells: BTreeSet<Cell> = meshes.iter().map(|m| shapes[*m].1).collect();
        rows.push((
            nodes.len(),
            low,
            high,
            doors,
            things,
            plugins.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>(),
            cells,
            ids,
            centre,
        ));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    println!(
        "{} floating parts (every triangle floating), {mixed} mixed components",
        rows.len()
    );
    for (n, low, high, doors, things, plugins, cells, ids, centre) in rows.iter().take(150) {
        println!(
            "  {n} tri, {low:.0}..{high:.0} above, doors {doors}, things near {things}, {plugins:?}, cells {:?}, meshes {:?}, at {:.0},{:.0},{:.0}",
            cells.iter().take(3).collect::<Vec<_>>(),
            ids.iter().take(3).collect::<Vec<_>>(),
            centre[0],
            centre[1],
            centre[2]
        );
    }
}

/// What is around one mesh: SURVEY_MESH="skyrim.esm:0B8801".
#[test]
#[ignore = "reads the real setup"]
fn debug_mesh() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let land = Land::new(&snapshot, &place);
    let data = snapshot.places.get(&place).unwrap();
    let wanted = std::env::var("SURVEY_MESH")
        .unwrap_or_default()
        .to_lowercase();
    let radius: f64 = std::env::var("SURVEY_RADIUS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(900.0);
    for (cell, cd) in &data.cells {
        for shape in cd
            .navmeshes
            .iter()
            .filter(|s| s.id.to_string().to_lowercase() == wanted)
        {
            println!("== cell {cell:?}: {} versions below", shape.id);
            for version in cd.navmeshes.iter().filter(|s| s.id == shape.id) {
                println!(
                    "   version {} used {} triangles {} doors {:?}",
                    version.plugin,
                    version.used,
                    version.triangles.len(),
                    version.doors
                );
            }
            let links: Vec<String> = shape
                .edges
                .iter()
                .flatten()
                .filter_map(|b| match b {
                    Beyond::Link { navmesh, triangle } => Some(format!("{navmesh}#{triangle}")),
                    _ => None,
                })
                .collect();
            println!("   links out: {links:?}");
            let mut lo = [f64::MAX; 3];
            let mut hi = [f64::MIN; 3];
            for v in &shape.vertices {
                for i in 0..3 {
                    lo[i] = lo[i].min(f64::from(v[i]));
                    hi[i] = hi[i].max(f64::from(v[i]));
                }
            }
            println!("   box {lo:?} .. {hi:?}");
            let mid = [
                (lo[0] + hi[0]) / 2.0,
                (lo[1] + hi[1]) / 2.0,
                (lo[2] + hi[2]) / 2.0,
            ];
            println!("   land at middle {:?}", land.at(mid[0], mid[1]));
            // Everything within radius flat distance of the box.
            let near = |p: [f64; 3]| {
                let dx = (lo[0] - p[0]).max(0.0).max(p[0] - hi[0]);
                let dy = (lo[1] - p[1]).max(0.0).max(p[1] - hi[1]);
                dx.hypot(dy)
            };
            let mut groups: BTreeMap<String, (usize, f64, f64, String)> = BTreeMap::new();
            for (c2, cd2) in &data.cells {
                if (c2.0 - cell.0).abs() > 2 || (c2.1 - cell.1).abs() > 2 {
                    continue;
                }
                for o in &cd2.objects {
                    let p = o.object.position.map(f64::from);
                    let d = near(p);
                    if d <= radius && !o.passable && o.model.is_some() {
                        let entry = groups
                            .entry(o.model.clone().unwrap_or_default())
                            .or_insert((0usize, f64::MAX, f64::MAX, o.object.plugin.clone()));
                        entry.0 += 1;
                        entry.1 = entry.1.min(d);
                        entry.2 = entry.2.min((p[2] - mid[2]).abs());
                    }
                }
                for d in &cd2.destinations {
                    let p = d.position.map(f64::from);
                    if near(p) <= 1500.0 {
                        println!(
                            "   destination {:?} {:?} {:?} dist {:.0} dz {:.0}",
                            d.kind,
                            d.name,
                            d.plugin,
                            near(p),
                            p[2] - mid[2]
                        );
                    }
                }
                for a in &cd2.anchors {
                    let p = a.position.map(f64::from);
                    if near(p) <= 1500.0 {
                        println!(
                            "   anchor {:?} {} dist {:.0} dz {:.0}",
                            a.kind,
                            a.plugin,
                            near(p),
                            p[2] - mid[2]
                        );
                    }
                }
                let mut listed: Vec<_> = groups.iter().collect();
                listed.sort_by(|a, b| {
                    a.1.2
                        .partial_cmp(&b.1.2)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                for (model, (count, d, dz, plugin)) in listed.into_iter().take(14) {
                    println!(
                        "   model {model} x{count} nearest {d:.0} flat, {dz:.0} high, by {plugin}"
                    );
                }
            }
        }
    }
}

/// Per mesh: how many triangles hang high, SURVEY_WORLD.
#[test]
#[ignore = "reads the real setup"]
fn per_mesh_heights() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let land = Land::new(&snapshot, &place);
    let data = snapshot.places.get(&place).unwrap();
    let limit: f64 = std::env::var("SURVEY_MIN_ABOVE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300.0);
    for (cell, cd) in &data.cells {
        for shape in cd.navmeshes.iter().filter(|s| s.used) {
            let mut high = 0usize;
            let mut most = f64::MIN;
            let mut links = 0usize;
            for (t, tri) in shape.triangles.iter().enumerate() {
                let Some(points) = middle(shape, *tri) else {
                    continue;
                };
                let mut least = f64::MAX;
                for p in points {
                    if let Some((g, w)) = land.at(p[0], p[1]) {
                        let floor = w.map_or(g, |w| w.max(g));
                        least = least.min(p[2] - floor);
                    }
                }
                if least > limit && least < f64::MAX {
                    high += 1;
                    most = most.max(least);
                    links += shape.edges[t]
                        .iter()
                        .filter(|b| matches!(b, Beyond::Link { .. }))
                        .count();
                }
            }
            if high > 0 {
                println!(
                    "{cell:?} {} {} ({:?}) {}/{} triangles above {limit}, most {most:.0}, links from those {links}, doors {}",
                    shape.id,
                    shape.plugin,
                    shape.place_name,
                    high,
                    shape.triangles.len(),
                    shape.doors.len()
                );
            }
        }
    }
}

/// The audit's detector without the game's own second scene: what is flagged
/// of the game's own meshes too.
pub struct Raw(pub mallet_engine::world::audited::AuditDetector);

impl mallet_engine::world::detect::CellDetector for Raw {
    fn version(&self) -> &str {
        "raw"
    }

    fn detect(
        &self,
        input: &mallet_engine::world::detect::CellInput<'_>,
    ) -> mallet_engine::world::detect::CellDetection {
        let copy = mallet_engine::world::detect::CellInput {
            place: input.place,
            cell: input.cell,
            navmeshes: input.navmeshes,
            ground: input.ground,
            ring_ground: input.ring_ground.clone(),
            roads: input.roads.clone(),
            destinations: input.destinations,
            anchors: input.anchors.clone(),
            objects: input.objects.clone(),
            official: None,
        };
        self.0.detect(&copy)
    }
}

/// Big objects around a mesh (any model whose box could hold it).
#[test]
#[ignore = "reads the real setup"]
fn big_objects_around() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let data = snapshot.places.get(&place).unwrap();
    let wanted = std::env::var("SURVEY_MESH")
        .unwrap_or_default()
        .to_lowercase();
    for (cell, cd) in &data.cells {
        for shape in cd
            .navmeshes
            .iter()
            .filter(|s| s.used && s.id.to_string().to_lowercase() == wanted)
        {
            let mut lo = [i32::MAX; 3];
            let mut hi = [i32::MIN; 3];
            for v in &shape.vertices {
                for i in 0..3 {
                    lo[i] = lo[i].min(v[i]);
                    hi[i] = hi[i].max(v[i]);
                }
            }
            println!("== {cell:?} {} box {lo:?}..{hi:?}", shape.id);
            for (c2, cd2) in &data.cells {
                if (c2.0 - cell.0).abs() > 2 || (c2.1 - cell.1).abs() > 2 {
                    continue;
                }
                for o in &cd2.objects {
                    let Some(b) = o.bounds else { continue };
                    if o.passable || o.model.is_none() {
                        continue;
                    }
                    // Bounds are of the model around its origin; test a generous reach.
                    let reach = (0..3)
                        .map(|i| (b.max[i] - b.min[i]).max(0))
                        .max()
                        .unwrap_or(0);
                    if reach < 600 {
                        continue;
                    }
                    let p = o.object.position;
                    let flat = (f64::from(p[0] - (lo[0] + hi[0]) / 2))
                        .hypot(f64::from(p[1] - (lo[1] + hi[1]) / 2));
                    if flat < f64::from(reach) + 600.0 {
                        println!(
                            "   {} at {:?} flat {flat:.0} box size {:?} model {:?} by {}",
                            o.object.id.local_id,
                            p,
                            [
                                b.max[0] - b.min[0],
                                b.max[1] - b.min[1],
                                b.max[2] - b.min[2]
                            ],
                            o.model,
                            o.object.plugin
                        );
                    }
                }
            }
        }
    }
}

/// The nets of one area: components with their size, depth under the water
/// and what hangs on them. SURVEY_RECT="x0,y0,x1,y1".
#[test]
#[ignore = "reads the real setup"]
fn nets_in_rect() {
    let name = world_name();
    let snapshot = read_world(&name);
    let place = PlaceKey::World(name.clone());
    let land = Land::new(&snapshot, &place);
    let data = snapshot.places.get(&place).unwrap();
    let rect: Vec<i32> = std::env::var("SURVEY_RECT")
        .unwrap_or_else(|_| "-46,33,-38,40".to_owned())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let inside = |c: &Cell| c.0 >= rect[0] && c.1 >= rect[1] && c.0 <= rect[2] && c.1 <= rect[3];
    let mut shapes: Vec<(&NavmeshShape, Cell)> = Vec::new();
    for (cell, cd) in &data.cells {
        for shape in cd.navmeshes.iter().filter(|s| s.used) {
            shapes.push((shape, *cell));
        }
    }
    let by_id: HashMap<_, usize> = shapes
        .iter()
        .enumerate()
        .map(|(at, (s, _))| (s.id.clone(), at))
        .collect();
    let mut parent: HashMap<Node, Node> = HashMap::new();
    fn find(parent: &mut HashMap<Node, Node>, n: Node) -> Node {
        let mut root = n;
        while let Some(&next) = parent.get(&root) {
            if next == root {
                break;
            }
            root = next;
        }
        parent.insert(n, root);
        root
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for i in 0..shape.triangles.len() as u32 {
            parent.insert((at, i), (at, i));
        }
    }
    for (at, (shape, _)) in shapes.iter().enumerate() {
        for (i, edges) in shape.edges.iter().enumerate() {
            for beyond in edges {
                let other = match beyond {
                    Beyond::Nothing => continue,
                    Beyond::Triangle(t) => (at, *t),
                    Beyond::Link { navmesh, triangle } => match by_id.get(navmesh) {
                        Some(o) => (*o, *triangle),
                        None => continue,
                    },
                };
                if !parent.contains_key(&other) {
                    continue;
                }
                let (a, b) = (find(&mut parent, (at, i as u32)), find(&mut parent, other));
                if a != b {
                    parent.insert(a, b);
                }
            }
        }
    }
    let mut comps: BTreeMap<Node, Vec<Node>> = BTreeMap::new();
    let keys: Vec<Node> = parent.keys().copied().collect();
    for n in keys {
        let r = find(&mut parent, n);
        comps.entry(r).or_default().push(n);
    }
    let mut by_size: BTreeMap<(String, usize), usize> = BTreeMap::new();
    let mut shown = 0;
    let mut depth_hist: BTreeMap<(String, &str), usize> = BTreeMap::new();
    let mut total = 0;
    let mut under = 0;
    let mut with_door = 0;
    let mut with_thing = 0;
    let mut sample = Vec::new();
    for (_, nodes) in &comps {
        let Some(&(m0, _)) = nodes.first() else {
            continue;
        };
        if !inside(&shapes[m0].1) {
            continue;
        }
        total += 1;
        let plugin = shapes[m0].0.plugin.clone();
        let size_class = match nodes.len() {
            1 => 1,
            2..=3 => 3,
            4..=10 => 10,
            11..=50 => 50,
            _ => 1000,
        };
        *by_size.entry((plugin.clone(), size_class)).or_default() += 1;
        // depth under water at the middle
        let mut centre = [0.0f64; 3];
        let mut n = 0.0f64;
        let mut doors = 0;
        let mut wet = 0;
        for (m, t) in nodes {
            let shape = shapes[*m].0;
            if let Some(p) = middle(shape, shape.triangles[*t as usize]) {
                for i in 0..3 {
                    centre[i] += p[3][i];
                }
                n += 1.0;
                if let Some((_, Some(w))) = land.at(p[3][0], p[3][1]) {
                    if p[3][2] < w {
                        wet += 1;
                    }
                }
            }
            if shape.doors.iter().any(|(d, _)| d == t) {
                doors += 1;
            }
        }
        for c in &mut centre {
            *c /= n.max(1.0);
        }
        if wet * 2 > nodes.len() {
            under += 1;
            let dz = land
                .at(centre[0], centre[1])
                .map_or(0.0, |(g, _)| centre[2] - g);
            let bucket = if dz > -300.0 {
                "on the sea floor (within 300)"
            } else if dz > -1000.0 {
                "300 to 1000 under it"
            } else {
                "more than 1000 under it"
            };
            *depth_hist.entry((plugin.clone(), bucket)).or_default() += 1usize;
        }
        if doors > 0 {
            with_door += 1;
        }
        let mut things = 0;
        for (cell, cd) in &data.cells {
            if (f64::from(cell.0) * 4096.0 - centre[0]).abs() > 8192.0
                || (f64::from(cell.1) * 4096.0 - centre[1]).abs() > 8192.0
            {
                continue;
            }
            things += cd
                .destinations
                .iter()
                .filter(|d| {
                    (f64::from(d.position[0]) - centre[0])
                        .hypot(f64::from(d.position[1]) - centre[1])
                        < 400.0
                        && (f64::from(d.position[2]) - centre[2]).abs() < 400.0
                })
                .count();
            things += cd
                .anchors
                .iter()
                .filter(|d| {
                    (f64::from(d.position[0]) - centre[0])
                        .hypot(f64::from(d.position[1]) - centre[1])
                        < 400.0
                        && (f64::from(d.position[2]) - centre[2]).abs() < 400.0
                })
                .count();
        }
        if things > 0 {
            with_thing += 1;
        }
        if shown < 40 && nodes.len() <= 3 && wet * 2 > nodes.len() {
            shown += 1;
            sample.push(format!(
                "   {} tri at {:.0},{:.0},{:.0} cell {:?} plugin {plugin} mesh {} things {things} doors {doors}",
                nodes.len(), centre[0], centre[1], centre[2], shapes[m0].1, shapes[m0].0.id
            ));
        }
    }
    println!(
        "{total} components in the rect, {under} mostly under water, {with_door} with a door, {with_thing} with a place/anchor within 400"
    );
    for ((plugin, size), count) in &by_size {
        println!("  {plugin}: components up to {size} triangles: {count}");
    }
    for ((plugin, bucket), count) in &depth_hist {
        println!("  under water, {plugin}: {bucket}: {count}");
    }
    for line in sample {
        println!("{line}");
    }
}

fn cross(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]
}

/// Classes of nonsense in the meshes of one worldspace, counted by who made
/// the version in use. SURVEY_WORLD (several, `;` separated).
#[test]
#[ignore = "reads the real setup"]
fn survey_classes() {
    let game = mallet_game_bethesda::Game::default();
    let worlds = std::env::var("SURVEY_WORLDS").unwrap_or_else(|_| "Tamriel".to_owned());
    for name in worlds.split(';') {
        let mut reader = SetupReader::new(&options()).unwrap();
        let mut scope = WorldScope::default();
        scope
            .places
            .insert(PlaceKey::World(name.to_owned()), CellChoice::WithNavmesh);
        let snapshot = reader.read(&scope);
        let place = PlaceKey::World(name.to_owned());
        let Some(data) = snapshot.places.get(&place) else {
            println!("== {name}: nothing");
            continue;
        };
        let land = Land::new(&snapshot, &place);
        #[derive(Default)]
        struct Count {
            mesh: BTreeSet<String>,
            tri: usize,
            examples: Vec<Cell>,
        }
        let mut classes: BTreeMap<(&str, bool), Count> = BTreeMap::new();
        let mut total = [0usize; 2];
        let mut hit = |class: &'static str, modded: bool, cell: Cell, id: String, n: usize| {
            let c = classes.entry((class, modded)).or_default();
            c.tri += n;
            c.mesh.insert(id);
            if c.examples.len() < 4 && !c.examples.contains(&cell) {
                c.examples.push(cell);
            }
        };
        for (cell, cd) in &data.cells {
            for shape in cd.navmeshes.iter().filter(|s| s.used) {
                let modded = !game.is_official(&shape.plugin);
                total[usize::from(modded)] += shape.triangles.len();
                let id = shape.id.to_string();
                let mut seen: HashMap<[[i32; 3]; 3], usize> = HashMap::new();
                for (t, tri) in shape.triangles.iter().enumerate() {
                    let Some(points) = middle(shape, *tri) else {
                        continue;
                    };
                    let n = cross(points[0], points[1], points[2]);
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    if len < 8.0 {
                        hit("degenerate (no area)", modded, *cell, id.clone(), 1);
                    } else if n[2].abs() / len < 0.3 {
                        hit("steeper than 72 degrees", modded, *cell, id.clone(), 1);
                    }
                    if let Some((g, w)) = land.at(points[3][0], points[3][1]) {
                        let wet = w.is_some_and(|w| points[3][2] < w);
                        let dz = points[3][2] - g;
                        if dz < -3000.0 {
                            hit(
                                if wet {
                                    "parked 3000+ under the land, under water"
                                } else {
                                    "parked 3000+ under the land"
                                },
                                modded,
                                *cell,
                                id.clone(),
                                1,
                            );
                        }
                        let floor = w.map_or(g, |w| w.max(g));
                        if points[3][2] - floor > 3000.0 {
                            hit("3000+ over the ground", modded, *cell, id.clone(), 1);
                        }
                    }
                    let mut key = [
                        shape.vertices[tri[0] as usize],
                        shape.vertices[tri[1] as usize],
                        shape.vertices[tri[2] as usize],
                    ];
                    key.sort_unstable();
                    if let Some(first) = seen.insert(key, t) {
                        let _ = first;
                        hit(
                            "same triangle twice in one mesh",
                            modded,
                            *cell,
                            id.clone(),
                            1,
                        );
                    }
                    for beyond in &shape.edges[t] {
                        if let Beyond::Triangle(o) = beyond {
                            let back = shape.edges.get(*o as usize).is_some_and(|e| {
                                e.iter()
                                    .any(|b| matches!(b, Beyond::Triangle(x) if *x as usize == t))
                            });
                            if !back {
                                hit(
                                    "edge that is not answered from the other side",
                                    modded,
                                    *cell,
                                    id.clone(),
                                    1,
                                );
                            }
                        }
                    }
                }
                if shape.triangles.len() == 1 {
                    hit("a mesh of one triangle", modded, *cell, id.clone(), 1);
                }
                // a triangle with a door but nothing around
            }
        }
        println!(
            "== {name}: {} game triangles, {} mod triangles",
            total[0], total[1]
        );
        for ((class, modded), c) in &classes {
            println!(
                "  {class} [{}]: {} triangles in {} meshes, e.g. {:?}",
                if *modded {
                    "a mod's version"
                } else {
                    "the game's own"
                },
                c.tri,
                c.mesh.len(),
                c.examples
            );
        }
    }
}

/// The check of places: SURVEY_PLACES="Tamriel 10,-24;Tamriel -16,25".
#[test]
#[ignore = "reads the real setup"]
fn check_places() {
    use mallet_core::paths_between::PathLocation;
    use mallet_core::world_module::WorldStyle;
    let opts = options();
    for each in std::env::var("SURVEY_PLACES")
        .unwrap_or_default()
        .split(';')
    {
        let Some((world, cell)) = each.trim().split_once(' ') else {
            continue;
        };
        let Some((x, y)) = cell.split_once(',') else {
            continue;
        };
        let location = PathLocation::Exterior {
            world: world.to_owned(),
            x: x.trim().parse().unwrap(),
            y: y.trim().parse().unwrap(),
        };
        let started = std::time::Instant::now();
        let Some(check) = mallet_engine::world_check_in(&opts, &location, &[], WorldStyle::Minimal)
        else {
            println!("== {each}: not readable");
            continue;
        };
        println!(
            "== {each} in {:?}: choice {:?}",
            started.elapsed(),
            check.choice.as_ref().map(|c| &c.steps)
        );
        for count in &check.buried {
            if count.buried + count.floating + count.uncertain > 0 {
                println!(
                    "   {} tri {} buried {} floating {} carried {} protected {} (by {:?}) needed {} dissolved {} uncertain {}",
                    count.navmesh,
                    count.triangles,
                    count.buried,
                    count.floating,
                    count.carried,
                    count.protected,
                    count.protected_by,
                    count.needed,
                    count.dissolved,
                    count.uncertain
                );
            }
        }
    }
}
