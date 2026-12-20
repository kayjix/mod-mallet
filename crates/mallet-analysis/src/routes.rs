//! The ways characters walk between the places that matter in an area
//! (ADR 0106).
//!
//! Skyrim has no footpaths laid down: a character's routine names where
//! to go, a door, a bed, a seat, a forge or the next marker of a patrol,
//! and the character finds the way there over the triangles of the
//! navigation meshes. [`ways`] finds those ways for the places of an area
//! over the same graph as [`crate::reachability`] (ADR 0059):
//!
//! - **between doors**: the doors and places of the world map ("hubs")
//!   joined by the shortest ways that join them all, a tree, so that the
//!   main ways of a place read like streets;
//! - **to a place**: each bed, seat or place of work from the hub nearest
//!   to it along the paths, where characters come from;
//! - **patrols**: two markers linked one after the other, as a guard
//!   walks from one to the next.
//!
//! A way is drawn as characters walk it, not from the middle of one
//! triangle to the next: pulled tight along the triangles it crosses (the
//! "funnel" of string pulling), and laid on them.
//!
//! With the paths as the current choices leave them, each way is found
//! again: it stays, gets much longer, breaks, or is new.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};

use mallet_core::facts::navmeshes::{NavmeshShape, PlacedDestination};
use mallet_core::facts::objects::Place;

use crate::reachability::{
    Graph, LONGER_BY, LONGER_RATIO, SNAP, distance, height_over, nearest_on_triangle,
    triangle_distance,
};

/// The most ways along linked markers that are followed.
pub const MOST_CHAINS: usize = 128;

/// The most ways looked for once more, one by one, with the paths as the
/// choices leave them; past it, a way counts as it is.
pub const MOST_SEARCHES: usize = 256;

/// How far apart, in game units, the points of a line are laid on the
/// triangles at most: about two metres.
const STEP: f64 = 128.0;

/// How far an edge of one triangle may lie from the next triangle of a
/// way and still be the edge characters cross, in game units; farther,
/// the way goes through a door.
const PORTAL_GAP: f64 = 32.0;

/// The side of the squares in which triangles are sorted to find the one
/// nearest a place, in game units.
const BUCKET: f64 = 512.0;

/// What a place is to the ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A door or a place of the world map: the ways between them make the
    /// main ways of the area.
    Hub,
    /// A bed, a seat, a place of work: reached from the nearest hub.
    Place,
    /// A marker of a chain: only the ways along the chain lead to it.
    Marker,
}

/// A place a way may start or end at.
#[derive(Debug, Clone, PartialEq)]
pub struct Stop {
    /// The cell it lies in inside, or its worldspace outside.
    pub place: Place,
    /// Where it stands, in game units.
    pub at: [f64; 3],
    /// What it is to the ways.
    pub role: Role,
}

/// What a way joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Join {
    /// Two hubs.
    Between,
    /// A hub with a place.
    ToPlace,
    /// Two linked markers.
    Chain,
}

/// What a change of the paths does to a way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It stays as it is, or gets shorter.
    Same,
    /// It gets much longer ([`LONGER_RATIO`], [`LONGER_BY`]).
    Longer,
    /// No way is left.
    Broken,
    /// It leads where none led before.
    New,
}

/// A way as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Its length over the middles of the triangles, in game units: what
    /// ways are compared by.
    pub length: f64,
    /// Its points on the triangles, in game units: one line for each side
    /// of a door it goes through.
    pub pieces: Vec<Vec<[f64; 3]>>,
}

impl Line {
    /// The length of the lines drawn, in game units.
    pub fn drawn_length(&self) -> f64 {
        self.pieces
            .iter()
            .flat_map(|piece| piece.windows(2))
            .map(|pair| match pair {
                [a, b] => distance(*a, *b),
                _ => 0.0,
            })
            .sum()
    }
}

/// One way between two places.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    /// Where it starts, by its place in the stops given.
    pub from: usize,
    /// Where it ends, by its place in the stops given.
    pub to: usize,
    /// What it joins.
    pub join: Join,
    /// What the change does to it; [`Change::Same`] without one.
    pub change: Change,
    /// The way before the change; `None` for a new way.
    pub before: Option<Line>,
    /// The way after the change, where it is longer or new.
    pub after: Option<Line>,
}

/// The ways between `stops` over the versions the game uses of `before`
/// (later versions of a mesh replace earlier ones), and what the paths
/// `after` do to them, where given. `destinations` tell which doors lead
/// through to which; `chains` are pairs of stops linked one after the
/// other, of which the first [`MOST_CHAINS`] are followed.
pub fn ways(
    before: &[NavmeshShape],
    after: Option<&[NavmeshShape]>,
    destinations: &[PlacedDestination],
    stops: &[Stop],
    chains: &[(usize, usize)],
) -> Vec<Way> {
    ways_moved(before, after, destinations, (stops, None), chains)
}

/// [`ways`] where the change also moves places: `now` are the stops where
/// they stand after it, one for each of `stops` (a list of another length
/// counts as no move). The ways after the change are found between the
/// places where they then stand; a way one of whose ends moved and that is
/// no longer than before is told as it runs now, so that it is drawn to the
/// place and not to where the place stood.
#[allow(clippy::too_many_lines)]
pub fn ways_moved(
    before: &[NavmeshShape],
    after: Option<&[NavmeshShape]>,
    destinations: &[PlacedDestination],
    (stops, now): (&[Stop], Option<&[Stop]>),
    chains: &[(usize, usize)],
) -> Vec<Way> {
    let now = now.filter(|now| now.len() == stops.len());
    let moved = |stop: usize| {
        now.is_some_and(|now| match (stops.get(stop), now.get(stop)) {
            (Some(was), Some(is)) => was
                .at
                .iter()
                .zip(&is.at)
                .any(|(was, is)| (was - is).abs() > 1e-6),
            _ => false,
        })
    };
    // Where places move the ways change, whatever the paths do.
    let unchanged: Vec<NavmeshShape>;
    let after = match (after, now) {
        (None, Some(_)) => {
            unchanged = before.to_vec();
            Some(unchanged.as_slice())
        }
        (after, _) => after,
    };
    let chains: Vec<(usize, usize)> = chains
        .iter()
        .copied()
        .filter(|(from, to)| from != to && *from < stops.len() && *to < stops.len())
        .take(MOST_CHAINS)
        .collect();
    let old = Network::new(Graph::new(before, destinations), stops, &chains);
    let Some(after) = after else {
        return old
            .found
            .iter()
            .map(|found| Way {
                from: found.from,
                to: found.to,
                join: found.join,
                change: Change::Same,
                before: Some(old.line(found)),
                after: None,
            })
            .collect();
    };
    let new = Network::new(
        Graph::new(after, destinations),
        now.unwrap_or(stops),
        &chains,
    );
    let mut searches = 0usize;
    let mut search = |network: &Network<'_>, from: usize, to: usize| -> Option<Option<Found>> {
        if searches >= MOST_SEARCHES {
            return None;
        }
        searches += 1;
        Some(network.search(from, to))
    };
    let new_by_key: HashMap<(usize, usize, Join), &Found> =
        new.found.iter().map(|found| (found.key(), found)).collect();
    let mut ways = Vec::new();
    for found in &old.found {
        let now = match new_by_key.get(&found.key()) {
            Some(now) => Some(Some((*now).clone())),
            None => search(&new, found.from, found.to).map(|now| {
                now.map(|mut now| {
                    now.join = found.join;
                    now
                })
            }),
        };
        let mut drawn = old.line(found);
        let (change, after) = match now {
            // Past the searches allowed, a way counts as it is.
            None => (Change::Same, None),
            Some(None) => (Change::Broken, None),
            Some(Some(now)) => {
                let longer = now.length >= found.length * LONGER_RATIO
                    && now.length - found.length >= LONGER_BY;
                if longer {
                    (Change::Longer, Some(new.line(&now)))
                } else {
                    // An end that moved: the way as it runs now.
                    if moved(found.from) || moved(found.to) {
                        drawn = new.line(&now);
                    }
                    (Change::Same, None)
                }
            }
        };
        ways.push(Way {
            from: found.from,
            to: found.to,
            join: found.join,
            change,
            before: Some(drawn),
            after,
        });
    }
    let old_keys: HashSet<(usize, usize, Join)> = old.found.iter().map(Found::key).collect();
    for found in &new.found {
        if old_keys.contains(&found.key()) {
            continue;
        }
        // A way that only joins other places than before, where a way
        // led all the same, is no new way.
        if let Some(was) = search(&old, found.from, found.to)
            && was.is_some()
        {
            continue;
        }
        ways.push(Way {
            from: found.from,
            to: found.to,
            join: found.join,
            change: Change::New,
            before: None,
            after: Some(new.line(found)),
        });
    }
    ways
}

/// A way found over one version of the paths, as the triangles it
/// crosses.
#[derive(Debug, Clone)]
struct Found {
    from: usize,
    to: usize,
    join: Join,
    /// Its length over the middles of the triangles.
    length: f64,
    /// The nodes it crosses, from `from` to `to`.
    nodes: Vec<usize>,
}

impl Found {
    fn key(&self) -> (usize, usize, Join) {
        (self.from.min(self.to), self.from.max(self.to), self.join)
    }
}

/// The ways between the stops over one version of the paths.
struct Network<'a> {
    graph: Graph<'a>,
    /// For each stop, the node it is reached on and the point of it
    /// nearest the stop.
    at: Vec<Option<(usize, [f64; 3])>>,
    found: Vec<Found>,
}

impl<'a> Network<'a> {
    fn new(graph: Graph<'a>, stops: &[Stop], chains: &[(usize, usize)]) -> Self {
        let buckets = Buckets::new(&graph);
        let at: Vec<Option<(usize, [f64; 3])>> = stops
            .iter()
            .map(|stop| buckets.snap(&graph, &stop.place, stop.at))
            .collect();
        let mut network = Self {
            graph,
            at,
            found: Vec::new(),
        };
        network.find(stops, chains);
        network
    }

    /// Finds the ways between hubs, to places and along chains.
    fn find(&mut self, stops: &[Stop], chains: &[(usize, usize)]) {
        let hubs = self.hubs(stops);
        let nearest = self.nearest(stops.len(), &hubs);
        let tree = Tree(&nearest.previous);
        self.between(&nearest, stops.len());

        // Each place from the hub nearest to it.
        for (index, stop) in stops.iter().enumerate() {
            if stop.role != Role::Place || nearest.is_hub.get(index).copied().unwrap_or(false) {
                continue;
            }
            let Some((node, _)) = self.at.get(index).copied().flatten() else {
                continue;
            };
            let (Some(&hub), Some(&total)) = (nearest.origin.get(node), nearest.length.get(node))
            else {
                continue;
            };
            if hub == usize::MAX || hub == index || !total.is_finite() {
                continue;
            }
            self.found.push(Found {
                from: hub,
                to: index,
                join: Join::ToPlace,
                length: total,
                nodes: tree.path(node),
            });
        }

        // Along the chains of linked markers.
        for &(from, to) in chains {
            if let Some(found) = self.search(from, to) {
                self.found.push(Found {
                    join: Join::Chain,
                    ..found
                });
            }
        }
    }

    /// The stops that are hubs: doors and places of the world map, and
    /// every place of a part of the paths without one, such as a camp in
    /// the wild, so that its places are joined among themselves.
    fn hubs(&self, stops: &[Stop]) -> Vec<usize> {
        let part = self.parts();
        let with_hub: HashSet<usize> = stops
            .iter()
            .zip(&self.at)
            .filter(|(stop, _)| stop.role == Role::Hub)
            .filter_map(|(_, at)| at.and_then(|(node, _)| part.get(node).copied()))
            .collect();
        stops
            .iter()
            .enumerate()
            .filter_map(|(index, stop)| {
                let (node, _) = self.at.get(index).copied().flatten()?;
                let hub = stop.role == Role::Hub
                    || (stop.role == Role::Place
                        && part.get(node).is_some_and(|part| !with_hub.contains(part)));
                hub.then_some(index)
            })
            .collect()
    }

    /// The shortest ways from every hub at once: each node learns the hub
    /// nearest to it.
    fn nearest(&self, stops: usize, hubs: &[usize]) -> Nearest {
        let nodes = self.graph.nodes.len();
        let mut length = vec![f64::INFINITY; nodes];
        let mut previous = vec![usize::MAX; nodes];
        let mut origin = vec![usize::MAX; nodes];
        let mut heap = BinaryHeap::new();
        let mut is_hub = vec![false; stops];
        for &hub in hubs {
            let Some((node, _)) = self.at.get(hub).copied().flatten() else {
                continue;
            };
            // Two hubs on one triangle, as the wings of a double door,
            // count as one.
            if origin.get(node).is_some_and(|known| *known != usize::MAX) {
                continue;
            }
            if let (Some(slot), Some(from), Some(flag)) = (
                length.get_mut(node),
                origin.get_mut(node),
                is_hub.get_mut(hub),
            ) {
                *slot = 0.0;
                *from = hub;
                *flag = true;
                heap.push(Step(0.0, node));
            }
        }
        while let Some(Step(so_far, node)) = heap.pop() {
            if length.get(node).is_none_or(|known| so_far > *known) {
                continue;
            }
            let from = origin.get(node).copied().unwrap_or(usize::MAX);
            for &(to, step) in self.graph.ways.get(node).into_iter().flatten() {
                let next = so_far + step;
                if let Some(slot) = length.get_mut(to)
                    && next < *slot
                {
                    *slot = next;
                    if let Some(back) = previous.get_mut(to) {
                        *back = node;
                    }
                    if let Some(slot) = origin.get_mut(to) {
                        *slot = from;
                    }
                    heap.push(Step(next, to));
                }
            }
        }
        Nearest {
            length,
            previous,
            origin,
            is_hub,
        }
    }

    /// The ways between hubs: of the steps where the regions of two hubs
    /// meet, the shortest for each pair, and of those the fewest that
    /// join every hub (Kruskal over the meeting places, which holds a tree
    /// of the shortest ways between them).
    fn between(&mut self, nearest: &Nearest, stops: usize) {
        let Nearest {
            length,
            previous,
            origin,
            ..
        } = nearest;
        let tree = Tree(previous);
        let mut meeting: BTreeMap<(usize, usize), Meeting> = BTreeMap::new();
        for (node, ways) in self.graph.ways.iter().enumerate() {
            let (Some(&a), Some(&da)) = (origin.get(node), length.get(node)) else {
                continue;
            };
            if a == usize::MAX {
                continue;
            }
            for &(other, step) in ways {
                let (Some(&b), Some(&db)) = (origin.get(other), length.get(other)) else {
                    continue;
                };
                if b == usize::MAX || b == a {
                    continue;
                }
                let total = da + step + db;
                let (key, ends) = if a < b {
                    ((a, b), (node, other))
                } else {
                    ((b, a), (other, node))
                };
                let better = meeting.get(&key).is_none_or(|known| total < known.length);
                if better {
                    meeting.insert(
                        key,
                        Meeting {
                            length: total,
                            near_from: ends.0,
                            near_to: ends.1,
                        },
                    );
                }
            }
        }
        let mut candidates: Vec<((usize, usize), Meeting)> = meeting.into_iter().collect();
        candidates.sort_by(|a, b| a.1.length.total_cmp(&b.1.length).then(a.0.cmp(&b.0)));
        let mut sets = Sets::new(stops);
        for ((a, b), meeting) in candidates {
            if !sets.join(a, b) {
                continue;
            }
            let mut nodes = tree.path(meeting.near_from);
            let mut back = tree.path(meeting.near_to);
            back.reverse();
            nodes.extend(back);
            self.found.push(Found {
                from: a,
                to: b,
                join: Join::Between,
                length: meeting.length,
                nodes,
            });
        }
    }

    /// For each node, the part of the paths it belongs to: the nodes it
    /// leads to and from, by the smallest of them.
    fn parts(&self) -> Vec<usize> {
        let mut part = vec![usize::MAX; self.graph.nodes.len()];
        for start in 0..part.len() {
            if part.get(start) != Some(&usize::MAX) {
                continue;
            }
            let mut stack = vec![start];
            while let Some(node) = stack.pop() {
                match part.get_mut(node) {
                    Some(slot) if *slot == usize::MAX => *slot = start,
                    _ => continue,
                }
                stack.extend(
                    self.graph
                        .ways
                        .get(node)
                        .into_iter()
                        .flatten()
                        .map(|(to, _)| *to),
                );
            }
        }
        part
    }

    /// The shortest way between two stops, if one leads there.
    fn search(&self, from: usize, to: usize) -> Option<Found> {
        let (start, _) = self.at.get(from).copied().flatten()?;
        let (goal, _) = self.at.get(to).copied().flatten()?;
        let nodes = self.graph.nodes.len();
        let mut length = vec![f64::INFINITY; nodes];
        let mut previous = vec![usize::MAX; nodes];
        let mut heap = BinaryHeap::new();
        *length.get_mut(start)? = 0.0;
        heap.push(Step(0.0, start));
        while let Some(Step(so_far, node)) = heap.pop() {
            if node == goal {
                break;
            }
            if length.get(node).is_none_or(|known| so_far > *known) {
                continue;
            }
            for &(next, step) in self.graph.ways.get(node).into_iter().flatten() {
                let total = so_far + step;
                if let Some(slot) = length.get_mut(next)
                    && total < *slot
                {
                    *slot = total;
                    if let Some(back) = previous.get_mut(next) {
                        *back = node;
                    }
                    heap.push(Step(total, next));
                }
            }
        }
        let total = length
            .get(goal)
            .copied()
            .filter(|total| total.is_finite())?;
        let tree = Tree(&previous);
        Some(Found {
            from,
            to,
            join: Join::Chain,
            length: total,
            nodes: tree.path(goal),
        })
    }

    /// How `found` is drawn: pulled tight along its triangles, from the
    /// point of its first stop to that of its last.
    fn line(&self, found: &Found) -> Line {
        let start = self.at.get(found.from).copied().flatten().map(|(_, at)| at);
        let end = self.at.get(found.to).copied().flatten().map(|(_, at)| at);
        let corners: Vec<[[f64; 3]; 3]> = found
            .nodes
            .iter()
            .filter_map(|node| self.graph.nodes.get(*node).map(|(_, _, corners)| *corners))
            .filter(|corners| corners.iter().flatten().all(|value| value.is_finite()))
            .collect();
        Line {
            length: found.length,
            pieces: pull_tight(&corners, start, end),
        }
    }
}

/// The corners of a triangle, in game units.
type Corners = [[f64; 3]; 3];

/// An edge crossed from one triangle to the next: its left and right
/// corner, seen walking.
type Gate = ([f64; 3], [f64; 3]);

/// The shortest ways from every hub at once.
struct Nearest {
    /// For each node, how far it lies from the nearest hub.
    length: Vec<f64>,
    /// For each node, the node it is reached from.
    previous: Vec<usize>,
    /// For each node, the nearest hub, by its place among the stops.
    origin: Vec<usize>,
    /// For each stop, whether a search started from it.
    is_hub: Vec<bool>,
}

/// Where the regions of two hubs meet most closely.
struct Meeting {
    /// The length of the way between the hubs through there.
    length: f64,
    /// The node on the side of the first hub.
    near_from: usize,
    /// The node on the side of the second hub.
    near_to: usize,
}

/// The shortest ways as one search left them: for each node, the node it
/// is reached from.
struct Tree<'t>(&'t [usize]);

impl Tree<'_> {
    /// The nodes from where the search started to `node`.
    fn path(&self, node: usize) -> Vec<usize> {
        let mut nodes = vec![node];
        let mut at = node;
        // A way visits each node once.
        for _ in 0..self.0.len() {
            match self.0.get(at) {
                Some(&back) if back != usize::MAX => {
                    nodes.push(back);
                    at = back;
                }
                _ => break,
            }
        }
        nodes.reverse();
        nodes
    }
}

/// Sets that are joined, to find the ways between hubs that join them all.
struct Sets(Vec<usize>);

impl Sets {
    fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    fn root(&mut self, mut item: usize) -> usize {
        for _ in 0..self.0.len() {
            match self.0.get(item) {
                Some(&parent) if parent != item => {
                    let grand = self.0.get(parent).copied().unwrap_or(parent);
                    if let Some(slot) = self.0.get_mut(item) {
                        *slot = grand;
                    }
                    item = parent;
                }
                _ => break,
            }
        }
        item
    }

    /// Joins the sets of `a` and `b`; `false` if they were one already.
    fn join(&mut self, a: usize, b: usize) -> bool {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return false;
        }
        if let Some(slot) = self.0.get_mut(a.max(b)) {
            *slot = a.min(b);
        }
        true
    }
}

/// The nodes of a graph by the squares their triangles cover, to find the
/// one nearest to a place quickly.
struct Buckets(HashMap<(i64, i64), Vec<usize>>);

impl Buckets {
    fn new(graph: &Graph<'_>) -> Self {
        let mut buckets: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (node, (_, _, corners)) in graph.nodes.iter().enumerate() {
            if !standable(graph, node) || corners.iter().flatten().any(|value| !value.is_finite()) {
                continue;
            }
            let low = |axis: usize| {
                corners
                    .iter()
                    .filter_map(|corner| corner.get(axis))
                    .fold(f64::INFINITY, |a, b| a.min(*b))
            };
            let high = |axis: usize| {
                corners
                    .iter()
                    .filter_map(|corner| corner.get(axis))
                    .fold(f64::NEG_INFINITY, |a, b| a.max(*b))
            };
            let (x0, x1) = (bucket(low(0)), bucket(high(0)));
            let (y0, y1) = (bucket(low(1)), bucket(high(1)));
            // A triangle of a broken mesh may span the world; it is put in
            // the squares of its corners only.
            if x1 - x0 > 64 || y1 - y0 > 64 {
                for corner in corners {
                    let [x, y, _] = *corner;
                    buckets
                        .entry((bucket(x), bucket(y)))
                        .or_default()
                        .push(node);
                }
                continue;
            }
            for x in x0..=x1 {
                for y in y0..=y1 {
                    buckets.entry((x, y)).or_default().push(node);
                }
            }
        }
        Self(buckets)
    }

    /// The node in `place` on which characters can stand nearest to `at`,
    /// within [`SNAP`], and the point of it nearest to `at`.
    fn snap(&self, graph: &Graph<'_>, place: &Place, at: [f64; 3]) -> Option<(usize, [f64; 3])> {
        let [x, y, _] = at;
        let mut best: Option<(usize, f64)> = None;
        let mut seen: HashSet<usize> = HashSet::new();
        for bx in bucket(x - SNAP)..=bucket(x + SNAP) {
            for by in bucket(y - SNAP)..=bucket(y + SNAP) {
                for &node in self.0.get(&(bx, by)).into_iter().flatten() {
                    if !seen.insert(node) {
                        continue;
                    }
                    let Some((shape, _, corners)) = graph.nodes.get(node) else {
                        continue;
                    };
                    if &shape.place != place {
                        continue;
                    }
                    let away = triangle_distance(corners, at);
                    if away <= SNAP && best.is_none_or(|(_, known)| away < known) {
                        best = Some((node, away));
                    }
                }
            }
        }
        let (node, _) = best?;
        let (_, _, corners) = graph.nodes.get(node)?;
        Some((node, nearest_on_triangle(corners, at)?))
    }
}

/// The square of the buckets a coordinate lies in.
#[allow(clippy::cast_possible_truncation)]
fn bucket(value: f64) -> i64 {
    // Clamped, so that the conversion keeps its value.
    (value / BUCKET).floor().clamp(-1.0e9, 1.0e9) as i64
}

/// Whether characters can stand on a node: it leads somewhere.
fn standable(graph: &Graph<'_>, node: usize) -> bool {
    graph.ways.get(node).is_some_and(|ways| !ways.is_empty())
        || graph.exits.get(node).copied().unwrap_or(false)
}

/// The way across the triangles `corridor`, one after the other, pulled
/// tight from `start` to `end` (the middles of the first and last where
/// not given), and laid on the triangles: one line for each run of
/// triangles that lead onto each other, broken where the way goes through
/// a door.
pub(crate) fn pull_tight(
    corridor: &[[[f64; 3]; 3]],
    start: Option<[f64; 3]>,
    end: Option<[f64; 3]>,
) -> Vec<Vec<[f64; 3]>> {
    // The runs, and the edge crossed from each triangle to the next.
    let mut runs: Vec<(Vec<Corners>, Vec<Gate>)> = Vec::new();
    let mut run: Vec<[[f64; 3]; 3]> = Vec::new();
    let mut portals: Vec<([f64; 3], [f64; 3])> = Vec::new();
    for triangle in corridor {
        if let Some(last) = run.last() {
            if let Some(portal) = portal(last, triangle) {
                portals.push(portal);
            } else {
                runs.push((std::mem::take(&mut run), std::mem::take(&mut portals)));
            }
        }
        run.push(*triangle);
    }
    if !run.is_empty() {
        runs.push((run, portals));
    }
    let count = runs.len();
    runs.into_iter()
        .enumerate()
        .filter_map(|(index, (run, crossed))| {
            let first = run.first()?;
            let last = run.last()?;
            let from = start
                .filter(|_| index == 0)
                .unwrap_or_else(|| middle(first));
            let to = end
                .filter(|_| index + 1 == count)
                .unwrap_or_else(|| middle(last));
            let mut gates = Vec::with_capacity(crossed.len() + 2);
            gates.push((from, from));
            gates.extend(crossed);
            gates.push((to, to));
            let tight = funnel(&gates);
            Some(lay(&tight, &run))
        })
        .collect()
}

/// The middle of a triangle.
fn middle([a, b, c]: &[[f64; 3]; 3]) -> [f64; 3] {
    [
        (a[0] + b[0] + c[0]) / 3.0,
        (a[1] + b[1] + c[1]) / 3.0,
        (a[2] + b[2] + c[2]) / 3.0,
    ]
}

/// The edge of `from` that leads onto `to`, as its left and right corner
/// seen walking from `from` to `to`; `None` if no edge of `from` touches
/// `to`, as where the way goes through a door.
fn portal(from: &Corners, to: &Corners) -> Option<Gate> {
    let [first, second, third] = *from;
    let (one, other) = [(first, second), (second, third), (third, first)]
        .into_iter()
        .map(|(one, other)| {
            let half = [
                f64::midpoint(one[0], other[0]),
                f64::midpoint(one[1], other[1]),
                f64::midpoint(one[2], other[2]),
            ];
            ((one, other), triangle_distance(to, half))
        })
        .filter(|(_, away)| *away <= PORTAL_GAP)
        .min_by(|x, y| x.1.total_cmp(&y.1))?
        .0;
    let (here, there) = (middle(from), middle(to));
    let ahead = [there[0] - here[0], there[1] - here[1]];
    let side = |point: [f64; 3]| ahead[0] * (point[1] - here[1]) - ahead[1] * (point[0] - here[0]);
    Some(if side(one) >= side(other) {
        (one, other)
    } else {
        (other, one)
    })
}

/// Twice the signed area of the triangle `a`, `b`, `c` seen from above:
/// positive where `c` lies right of the way from `a` to `b`.
fn area2(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    (c[0] - a[0]) * (b[1] - a[1]) - (b[0] - a[0]) * (c[1] - a[1])
}

/// Twice an area seen from above, in square game units, small enough for
/// three points to count as lying on one line.
const FLAT: f64 = 1e-6;

/// Whether two points are the same seen from above.
fn same(a: [f64; 3], b: [f64; 3]) -> bool {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) < 1e-6
}

/// The shortest way seen from above through `gates`, each a left and a
/// right corner, the first and last a single point each (the simple
/// funnel of string pulling). Its points are the corners where it turns.
pub(crate) fn funnel(gates: &[([f64; 3], [f64; 3])]) -> Vec<[f64; 3]> {
    let (Some(&(start, _)), Some(&(end, _))) = (gates.first(), gates.last()) else {
        return Vec::new();
    };
    let mut path = vec![start];
    let (mut apex, mut left, mut right) = (start, start, start);
    let (mut apex_at, mut left_at, mut right_at) = (0usize, 0usize, 0usize);
    let mut index = 1usize;
    // Each turn moves the apex on; this bounds a broken input.
    let mut left_turns = gates.len().saturating_mul(4).saturating_add(16);
    while index < gates.len() && left_turns > 0 {
        left_turns -= 1;
        let Some(&(next_left, next_right)) = gates.get(index) else {
            break;
        };
        if area2(apex, right, next_right) <= FLAT {
            if same(apex, right) || area2(apex, left, next_right) > -FLAT {
                right = next_right;
                right_at = index;
            } else if left_at > apex_at {
                // The right side crosses the left: the way turns at the
                // left corner.
                if !path.last().is_some_and(|last| same(*last, left)) {
                    path.push(left);
                }
                apex = left;
                apex_at = left_at;
                right = apex;
                right_at = apex_at;
                index = apex_at + 1;
                continue;
            }
        }
        if area2(apex, left, next_left) >= -FLAT {
            if same(apex, left) || area2(apex, right, next_left) < FLAT {
                left = next_left;
                left_at = index;
            } else if right_at > apex_at {
                if !path.last().is_some_and(|last| same(*last, right)) {
                    path.push(right);
                }
                apex = right;
                apex_at = right_at;
                left = apex;
                left_at = apex_at;
                index = apex_at + 1;
                continue;
            }
        }
        index += 1;
    }
    if !path.last().is_some_and(|last| same(*last, end)) {
        path.push(end);
    }
    path
}

/// The points `tight` laid on the triangles `run`: a point at most every
/// [`STEP`] (a stretch of more than 256 steps is spaced wider), at the height
/// of the triangle under it.
fn lay(tight: &[[f64; 3]], run: &[[[f64; 3]; 3]]) -> Vec<[f64; 3]> {
    let mut laid: Vec<[f64; 3]> = Vec::new();
    // The triangles follow the way, so the search goes on from the last
    // one found.
    let mut from = 0usize;
    let mut height = |at: [f64; 3]| -> f64 {
        let window = run.iter().enumerate().skip(from).take(64);
        for (index, corners) in window {
            if let Some(height) = height_over(corners, at) {
                from = index;
                return height;
            }
        }
        at[2]
    };
    for pair in tight.windows(2) {
        let [a, b] = pair else {
            continue;
        };
        let across = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let steps = steps_of(across);
        for step in 0..steps {
            let share = f64::from(step) / f64::from(steps);
            let mut at = [
                a[0] + (b[0] - a[0]) * share,
                a[1] + (b[1] - a[1]) * share,
                a[2] + (b[2] - a[2]) * share,
            ];
            if step > 0 {
                at[2] = height(at);
            }
            laid.push(at);
        }
    }
    if let Some(last) = tight.last() {
        laid.push(*last);
    }
    laid
}

/// Into how many steps a stretch `across` units long is cut.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn steps_of(across: f64) -> u32 {
    // Clamped before converting.
    (across / STEP).ceil().clamp(1.0, 256.0) as u32
}

/// An entry of the queue of the shortest ways, the shortest first.
struct Step(f64, usize);

impl PartialEq for Step {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Step {}

impl PartialOrd for Step {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Step {
    fn cmp(&self, other: &Self) -> Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

#[cfg(test)]
mod tests {
    use mallet_core::facts::RecordId;
    use mallet_core::facts::navmeshes::Beyond;
    use proptest::prelude::*;

    use super::*;

    fn id(local_id: u32) -> RecordId {
        RecordId {
            plugin: "skyrim.esm".to_owned(),
            local_id,
        }
    }

    fn world() -> Place {
        Place::Exterior {
            worldspace: id(0x3C),
        }
    }

    /// The side of a square of the grids, in game units.
    const SIDE: i32 = 300;

    /// A navigation mesh over the squares `cells` (column, row), two
    /// triangles each; triangles that share an edge lead onto each other.
    fn grid(cells: &[(i32, i32)]) -> NavmeshShape {
        let mut vertices: Vec<[i32; 3]> = Vec::new();
        let mut vertex = |x: i32, y: i32| -> u32 {
            let point = [x * SIDE, y * SIDE, 0];
            let index = vertices
                .iter()
                .position(|known| *known == point)
                .unwrap_or_else(|| {
                    vertices.push(point);
                    vertices.len() - 1
                });
            u32::try_from(index).unwrap()
        };
        let mut triangles = Vec::new();
        for &(x, y) in cells {
            let corners = [
                vertex(x, y),
                vertex(x + 1, y),
                vertex(x + 1, y + 1),
                vertex(x, y + 1),
            ];
            triangles.push([corners[0], corners[1], corners[2]]);
            triangles.push([corners[0], corners[2], corners[3]]);
        }
        let edges = triangles
            .iter()
            .enumerate()
            .map(|(index, corners)| {
                let mut edges = [Beyond::Nothing, Beyond::Nothing, Beyond::Nothing];
                for (edge, slot) in edges.iter_mut().enumerate() {
                    let (a, b) = (corners[edge], corners[(edge + 1) % 3]);
                    if let Some(other) = triangles.iter().enumerate().position(|(other, them)| {
                        other != index && them.contains(&a) && them.contains(&b)
                    }) {
                        *slot = Beyond::Triangle(u32::try_from(other).unwrap());
                    }
                }
                edges
            })
            .collect();
        NavmeshShape {
            id: id(0x100),
            plugin: "Skyrim.esm".to_owned(),
            used: true,
            place: world(),
            place_name: None,
            vertices,
            triangles,
            edges,
            doors: Vec::new(),
        }
    }

    /// The middle of square (`x`, `y`), in game units.
    fn square(x: i32, y: i32) -> [f64; 3] {
        [
            f64::from(x * SIDE + SIDE / 2),
            f64::from(y * SIDE + SIDE / 2),
            0.0,
        ]
    }

    fn stop(x: i32, y: i32, role: Role) -> Stop {
        Stop {
            place: world(),
            at: square(x, y),
            role,
        }
    }

    /// A strip of squares from (0, 0) to (`length` - 1, 0).
    fn strip(length: i32) -> Vec<(i32, i32)> {
        (0..length).map(|x| (x, 0)).collect()
    }

    /// The mesh with the triangles of the squares `gone` cut out.
    fn without(cells: &[(i32, i32)], gone: &[(i32, i32)]) -> NavmeshShape {
        let kept: Vec<(i32, i32)> = cells
            .iter()
            .copied()
            .filter(|cell| !gone.contains(cell))
            .collect();
        grid(&kept)
    }

    #[test]
    fn doors_are_joined_and_places_reached_from_the_nearest() {
        let mesh = grid(&strip(12));
        let stops = [
            stop(0, 0, Role::Hub),
            stop(11, 0, Role::Hub),
            stop(9, 0, Role::Place),
        ];
        let ways = ways(&[mesh], None, &[], &stops, &[]);
        let joins: Vec<(usize, usize, Join)> = ways
            .iter()
            .map(|way| (way.from, way.to, way.join))
            .collect();
        assert_eq!(joins, vec![(0, 1, Join::Between), (1, 2, Join::ToPlace)]);
        assert!(ways.iter().all(|way| way.change == Change::Same));
    }

    #[test]
    fn a_way_along_a_straight_strip_is_straight() {
        let mesh = grid(&strip(10));
        let stops = [stop(0, 0, Role::Hub), stop(9, 0, Role::Hub)];
        let ways = ways(&[mesh], None, &[], &stops, &[]);
        let [way] = ways.as_slice() else {
            panic!("one way: {ways:?}");
        };
        let line = way.before.as_ref().unwrap();
        let [piece] = line.pieces.as_slice() else {
            panic!("one piece");
        };
        // Every point lies on the straight line between the stops.
        assert!(piece.iter().all(|point| (point[1] - 150.0).abs() < 1e-6));
        assert!((line.drawn_length() - 2700.0).abs() < 1e-6);
        // Laid every two metres or so.
        assert!(piece.len() >= 22);
    }

    #[test]
    fn a_way_round_a_corner_turns_at_the_corner() {
        // An L: along the bottom row, then up the last column.
        let mut cells = strip(6);
        cells.extend((1..6).map(|y| (5, y)));
        let mesh = grid(&cells);
        let stops = [stop(0, 0, Role::Hub), stop(5, 5, Role::Hub)];
        let ways = ways(&[mesh], None, &[], &stops, &[]);
        let line = ways.first().unwrap().before.as_ref().unwrap();
        let piece = line.pieces.first().unwrap();
        // The inner corner of the L.
        let corner = [1500.0, 300.0];
        assert!(
            piece
                .iter()
                .any(|point| (point[0] - corner[0]).abs() < 1e-6
                    && (point[1] - corner[1]).abs() < 1e-6),
            "{piece:?}"
        );
        // Shorter than through the middles of the triangles.
        assert!(line.drawn_length() < line.length);
    }

    /// Where a line ends, in whole game units.
    fn end_of(line: &Line) -> [i32; 2] {
        let point = line.pieces.last().and_then(|piece| piece.last()).unwrap();
        #[allow(clippy::cast_possible_truncation)]
        let whole = |value: f64| value.round() as i32;
        [whole(point[0]), whole(point[1])]
    }

    #[test]
    fn a_way_follows_a_place_that_was_moved_along_the_paths() {
        let mesh = grid(&strip(12));
        // A door and a seat; the seat moves two squares on, not much farther.
        let stops = [stop(0, 0, Role::Hub), stop(8, 0, Role::Place)];
        let now = [stop(0, 0, Role::Hub), stop(10, 0, Role::Place)];
        let ways = ways_moved(
            std::slice::from_ref(&mesh),
            None,
            &[],
            (&stops, Some(&now)),
            &[],
        );
        let [way] = ways.as_slice() else {
            panic!("one way: {ways:?}");
        };
        assert_eq!(way.change, Change::Same);
        // Drawn to where the seat stands now, not to where it stood.
        let [x, _] = end_of(way.before.as_ref().unwrap());
        assert_eq!(x, 10 * SIDE + SIDE / 2);
        // Without the move it ends where the seat stands.
        let plain = super::ways(std::slice::from_ref(&mesh), None, &[], &stops, &[]);
        assert_eq!(
            end_of(plain[0].before.as_ref().unwrap())[0],
            8 * SIDE + SIDE / 2
        );
    }

    #[test]
    fn a_way_to_a_place_moved_off_the_paths_breaks_and_onto_carried_paths_holds() {
        let cells = strip(8);
        let mesh = grid(&cells);
        let stops = [stop(0, 0, Role::Hub), stop(6, 0, Role::Place)];
        // The seat is moved far to the north, where no paths are.
        let now = [stop(0, 0, Role::Hub), stop(6, 9, Role::Place)];
        let ways = ways_moved(
            std::slice::from_ref(&mesh),
            None,
            &[],
            (&stops, Some(&now)),
            &[],
        );
        assert_eq!(ways.len(), 1);
        assert_eq!(ways[0].change, Change::Broken);
        // The paths go along: a strip up to where the seat now stands.
        let mut carried = cells.clone();
        carried.extend((1..=9).map(|y| (6, y)));
        let after = [grid(&carried)];
        let ways = ways_moved(&[mesh], Some(&after), &[], (&stops, Some(&now)), &[]);
        assert_eq!(ways.len(), 1);
        assert_eq!(ways[0].change, Change::Longer);
        assert_eq!(
            end_of(ways[0].after.as_ref().unwrap()),
            [6 * SIDE + SIDE / 2, 9 * SIDE + SIDE / 2]
        );
    }

    #[test]
    fn a_way_cut_through_breaks() {
        let cells = strip(8);
        let stops = [stop(0, 0, Role::Hub), stop(7, 0, Role::Hub)];
        let after = [without(&cells, &[(4, 0)])];
        let ways = ways(&[grid(&cells)], Some(&after), &[], &stops, &[]);
        let [way] = ways.as_slice() else {
            panic!("one way: {ways:?}");
        };
        assert_eq!(way.change, Change::Broken);
        assert!(way.after.is_none());
    }

    #[test]
    fn a_detour_counts_as_longer() {
        // A U: the bottom of the U is the only way after the bridge
        // across its top is gone.
        let mut cells: Vec<(i32, i32)> = (0..20).map(|y| (0, y)).collect();
        cells.extend((0..20).map(|y| (2, y)));
        cells.push((1, 0));
        cells.push((1, 19));
        let stops = [stop(0, 19, Role::Hub), stop(2, 19, Role::Hub)];
        let after = [without(&cells, &[(1, 19)])];
        let ways = ways(&[grid(&cells)], Some(&after), &[], &stops, &[]);
        let [way] = ways.as_slice() else {
            panic!("one way: {ways:?}");
        };
        assert_eq!(way.change, Change::Longer);
        let after = way.after.as_ref().unwrap();
        assert!(after.length > way.before.as_ref().unwrap().length * 5.0);
    }

    #[test]
    fn a_way_laid_new_is_new() {
        let cells = strip(6);
        let stops = [stop(0, 0, Role::Hub), stop(5, 0, Role::Hub)];
        let before = [without(&cells, &[(3, 0)])];
        let ways = ways(&before, Some(&[grid(&cells)]), &[], &stops, &[]);
        let changes: Vec<Change> = ways.iter().map(|way| way.change).collect();
        assert_eq!(changes, vec![Change::New]);
    }

    #[test]
    fn places_without_a_door_are_joined_among_themselves() {
        let mesh = grid(&strip(6));
        let stops = [
            stop(0, 0, Role::Place),
            stop(5, 0, Role::Place),
            stop(3, 0, Role::Marker),
        ];
        let ways = ways(&[mesh], None, &[], &stops, &[]);
        let joins: Vec<(usize, usize, Join)> = ways
            .iter()
            .map(|way| (way.from, way.to, way.join))
            .collect();
        assert_eq!(joins, vec![(0, 1, Join::Between)]);
    }

    #[test]
    fn linked_markers_are_walked_one_after_the_other() {
        let mesh = grid(&strip(6));
        let stops = [
            stop(0, 0, Role::Marker),
            stop(5, 0, Role::Marker),
            stop(2, 0, Role::Marker),
        ];
        let ways = ways(&[mesh], None, &[], &stops, &[(0, 1), (1, 2), (2, 2)]);
        let joins: Vec<(usize, usize, Join)> = ways
            .iter()
            .map(|way| (way.from, way.to, way.join))
            .collect();
        assert_eq!(joins, vec![(0, 1, Join::Chain), (1, 2, Join::Chain)]);
    }

    #[test]
    fn a_place_off_the_paths_has_no_way() {
        let mesh = grid(&strip(4));
        let mut far = stop(2, 0, Role::Place);
        far.at[1] += 2000.0;
        let stops = [stop(0, 0, Role::Hub), far];
        assert_eq!(ways(&[mesh], None, &[], &stops, &[]), Vec::new());
    }

    /// The length of a way seen from above through the middles of the
    /// edges crossed.
    fn through_middles(gates: &[([f64; 3], [f64; 3])]) -> f64 {
        let points: Vec<[f64; 3]> = gates
            .iter()
            .map(|(l, r)| [f64::midpoint(l[0], r[0]), f64::midpoint(l[1], r[1]), 0.0])
            .collect();
        points
            .windows(2)
            .map(|pair| {
                ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][1] - pair[0][1]).powi(2)).sqrt()
            })
            .sum()
    }

    fn flat_length(points: &[[f64; 3]]) -> f64 {
        points
            .windows(2)
            .map(|pair| {
                ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][1] - pair[0][1]).powi(2)).sqrt()
            })
            .sum()
    }

    proptest! {
        #[test]
        fn the_funnel_never_panics(
            raw in proptest::collection::vec(
                ((-1.0e4f64..1.0e4, -1.0e4f64..1.0e4), (-1.0e4f64..1.0e4, -1.0e4f64..1.0e4)),
                0..40,
            ),
        ) {
            let gates: Vec<([f64; 3], [f64; 3])> = raw
                .iter()
                .map(|((a, b), (c, d))| ([*a, *b, 0.0], [*c, *d, 0.0]))
                .collect();
            let path = funnel(&gates);
            if let (Some(first), Some(last)) = (gates.first(), gates.last()) {
                prop_assert!(same(*path.first().unwrap(), first.0));
                prop_assert!(same(*path.last().unwrap(), last.0));
            } else {
                prop_assert!(path.is_empty());
            }
        }

        #[test]
        fn ways_stay_on_the_paths(
            cells in proptest::collection::btree_set((0i32..8, 0i32..8), 1..40),
            picks in proptest::collection::vec((0usize..64, 0u8..3), 1..8),
            gone in proptest::collection::btree_set((0i32..8, 0i32..8), 0..6),
        ) {
            let cells: Vec<(i32, i32)> = cells.into_iter().collect();
            let gone: Vec<(i32, i32)> = gone.into_iter().collect();
            let stops: Vec<Stop> = picks
                .iter()
                .filter_map(|(pick, role)| {
                    let (x, y) = *cells.get(pick % cells.len())?;
                    let role = match role {
                        0 => Role::Hub,
                        1 => Role::Place,
                        _ => Role::Marker,
                    };
                    Some(stop(x, y, role))
                })
                .collect();
            let chains: Vec<(usize, usize)> =
                (1..stops.len()).map(|index| (index - 1, index)).collect();
            let before = grid(&cells);
            let after = without(&cells, &gone);
            let found = ways(
                std::slice::from_ref(&before),
                Some(std::slice::from_ref(&after)),
                &[],
                &stops,
                &chains,
            );
            let triangles: Vec<[[f64; 3]; 3]> = before
                .triangles
                .iter()
                .filter_map(|triangle| crate::geometry::mesh_corners(&before, *triangle))
                .collect();
            for way in &found {
                for line in way.before.iter().chain(&way.after) {
                    for point in line.pieces.iter().flatten() {
                        prop_assert!(point.iter().all(|value| value.is_finite()));
                        let on = triangles
                            .iter()
                            .any(|corners| triangle_distance(corners, *point) <= 1.0e-3);
                        prop_assert!(on, "{point:?} lies off the paths");
                    }
                }
            }
        }

        #[test]
        fn the_funnel_is_no_longer_than_through_the_middles_of_the_edges(
            length in 2i32..30,
            turns in proptest::collection::vec(0u8..2, 30),
        ) {
            // A staircase of squares, going right or up.
            let (mut x, mut y) = (0, 0);
            let mut cells = vec![(x, y)];
            for turn in turns.iter().take(usize::try_from(length).unwrap()) {
                if *turn == 0 { x += 1 } else { y += 1 }
                cells.push((x, y));
            }
            let mesh = grid(&cells);
            let corridor: Vec<[[f64; 3]; 3]> = {
                let graph = Graph::new(std::slice::from_ref(&mesh), &[]);
                let stops = [
                    stop(0, 0, Role::Hub),
                    stop(x, y, Role::Hub),
                ];
                let network = Network::new(graph, &stops, &[]);
                let found = network.search(0, 1).unwrap();
                found
                    .nodes
                    .iter()
                    .map(|node| network.graph.nodes[*node].2)
                    .collect()
            };
            let mut gates = vec![(square(0, 0), square(0, 0))];
            for pair in corridor.windows(2) {
                gates.push(portal(&pair[0], &pair[1]).unwrap());
            }
            gates.push((square(x, y), square(x, y)));
            let tight = funnel(&gates);
            prop_assert!(flat_length(&tight) <= through_middles(&gates) + 1.0e-6);
        }
    }
}
