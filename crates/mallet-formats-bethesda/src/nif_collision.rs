//! The collision of a mesh, as triangles: what the game lets characters
//! and objects bump into, not what it draws (ADR 0119).
//!
//! A mesh of Skyrim or Skyrim Special Edition carries a Havok collision
//! for most of what it shows. It hangs from a node as a chain of blocks:
//!
//! ```text
//! node -> bhkCollisionObject -> bhkRigidBody (or bhkRigidBodyT)
//!      -> shapes: boxes, spheres, capsules, convex hulls, lists,
//!         transformed shapes, MOPP trees around compressed meshes
//!         or packed triangle strips
//! ```
//!
//! The reader follows the chain from every node and gives all shapes as
//! triangles in the mesh's own space and in game units: Havok measures in
//! metres, the game in units of about 1.4 centimetres, so every length is
//! multiplied by [`HAVOK_SCALE`]. Primitives become small triangle
//! meshes. Bodies on layers that stop nobody (triggers, line-of-sight
//! probes, sound zones) are left out. Shapes of other kinds are skipped,
//! and so is everything the reader cannot follow; what was read up to
//! there stays. Like everything that reads files of mods, nothing here
//! trusts a size or an index in the file (ADR 0013).

use std::collections::HashSet;

use crate::Bytes;
use crate::nif::{NifError, blocks};
use crate::nif_geometry::{Transform, half, place, read_av_object, reference};

/// How many game units a Havok metre is in Skyrim.
pub const HAVOK_SCALE: f32 = 69.991_25;

/// The oldest and newest Bethesda variant of the format whose collision
/// is read: Skyrim (83) and Skyrim Special Edition (100).
const VARIANTS: std::ops::RangeInclusive<u32> = 83..=100;

/// The most triangles read from one mesh; the games' largest collision is
/// a good deal smaller.
const MOST_TRIANGLES: usize = 600_000;

/// How deep shapes may be nested.
const MOST_DEPTH: u32 = 16;

/// The most shapes followed in one mesh.
const MOST_SHAPES: usize = 100_000;

/// The most sub shapes of one list.
const MOST_PARTS: u32 = 4096;

/// The most points of a convex hull that is built without being given its
/// faces.
const MOST_HULL_POINTS: usize = 48;

/// The collision layers (the first byte of a body's filter) whose bodies
/// stop nobody: triggers, zones for sounds and effects, probes for line of
/// sight, the camera and picking, and what is turned off.
const NOT_SOLID_LAYERS: [u8; 17] = [
    12, // trigger
    15, // non-collidable
    16, // cloud trap
    18, // portal
    21, // acoustic space
    22, // actor zone
    23, // projectile zone
    24, // gas trap
    34, // avoid box
    35, // collision box
    36, // camera sphere
    37, // door detection
    38, // cone projectile
    39, // camera pick
    40, // item picker
    41, // line of sight
    42, // pathing pick
];

/// The collision of a mesh: triangles in the mesh's space, in game units.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Collision {
    /// The points, three numbers each.
    pub positions: Vec<f32>,
    /// The triangles, three point numbers each.
    pub indices: Vec<u32>,
    /// How many bodies it is made of.
    pub bodies: usize,
}

impl Collision {
    /// Whether there is no triangle.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }
}

/// The collision of the mesh in `data`. Empty if the mesh has none, is of
/// a game whose collision is not read (Oblivion, Fallout), or has only
/// shapes of kinds that are not read.
///
/// # Errors
///
/// If the data is not a mesh. A mesh of a version this reader does not support
/// gives no collision, not an error.
pub fn collision(data: &[u8]) -> Result<Collision, NifError> {
    if crate::nif_oblivion::has_oblivion_version(data) {
        return Ok(Collision::default());
    }
    let (bs_version, found, _) = blocks(data)?;
    if !VARIANTS.contains(&bs_version) {
        return Ok(Collision::default());
    }
    let block = |index: usize| -> Option<(&str, &[u8])> {
        let info = found.get(index)?;
        Some((
            info.kind.as_str(),
            data.get(info.start..info.start.checked_add(info.size)?)?,
        ))
    };
    let (world, _) = place(&block, bs_version);
    let mut reader = Reader {
        block: &block,
        out: Collision::default(),
        shapes: 0,
    };
    // In the order of the file, so the result does not depend on how the
    // map is laid out.
    for (index, (kind, bytes)) in (0..found.len()).filter_map(|i| Some((i, block(i)?))) {
        if !kind.ends_with("Node") {
            continue;
        }
        let Some(node) = world.get(&index) else {
            continue;
        };
        let Some(object) = read_av_object(&mut Bytes::new(bytes), bs_version) else {
            continue;
        };
        if let Some(collision) = object.collision {
            reader.object(collision, node);
        }
    }
    Ok(reader.out)
}

struct Reader<'a> {
    block: &'a dyn Fn(usize) -> Option<(&'a str, &'a [u8])>,
    out: Collision,
    shapes: usize,
}

type Point = [f32; 3];

impl<'a> Reader<'a> {
    fn get(&self, index: usize) -> Option<(&'a str, &'a [u8])> {
        (self.block)(index)
    }

    /// A collision object of a node placed at `node`.
    fn object(&mut self, index: usize, node: &Transform) {
        let Some((kind, bytes)) = self.get(index) else {
            return;
        };
        if !matches!(kind, "bhkCollisionObject" | "bhkBlendCollisionObject") {
            return;
        }
        // Target, flags, body.
        let mut bytes = Bytes::new(bytes);
        let body = (|| {
            bytes.u32()?;
            bytes.u16()?;
            reference(bytes.u32()?)
        })();
        if let Some(body) = body {
            self.body(body, node);
        }
    }

    /// A rigid body, whose shape lies where `node` is.
    fn body(&mut self, index: usize, node: &Transform) {
        let Some((kind, bytes)) = self.get(index) else {
            return;
        };
        if !matches!(kind, "bhkRigidBody" | "bhkRigidBodyT") {
            return;
        }
        let mut bytes = Bytes::new(bytes);
        let Some(shape) = bytes.u32().and_then(reference) else {
            return;
        };
        let Some(layer) = bytes.u8() else {
            return;
        };
        if NOT_SOLID_LAYERS.contains(&(layer & 0x7f)) {
            return;
        }
        // Behind the filter: three more bytes of it, the world object's
        // data, the collision response, two shorts, the filter again and
        // eight unused bytes, the response again, then where the body is.
        let transform = (|| {
            bytes.skip(3 + 20 + 4 + 4 + 4 + 4 + 4 + 4)?;
            let translation = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
            bytes.f32()?;
            let rotation = quaternion([bytes.f32()?, bytes.f32()?, bytes.f32()?, bytes.f32()?]);
            Some(Transform {
                rotation,
                translation: translation.map(|value| value * HAVOK_SCALE),
                scale: 1.0,
            })
        })();
        // Only a body "with transform" is moved by it.
        let placed = match (kind, transform) {
            ("bhkRigidBodyT", Some(own)) => own.within(node),
            _ => *node,
        };
        let before = self.out.indices.len();
        self.shape(shape, &placed, 0);
        if self.out.indices.len() > before {
            self.out.bodies += 1;
        }
    }

    /// A shape placed at `at`: its triangles are added.
    fn shape(&mut self, index: usize, at: &Transform, depth: u32) {
        self.shapes += 1;
        if depth > MOST_DEPTH
            || self.shapes > MOST_SHAPES
            || self.out.indices.len() / 3 > MOST_TRIANGLES
        {
            return;
        }
        let Some((kind, bytes)) = self.get(index) else {
            return;
        };
        match kind {
            "bhkBoxShape" => {
                if let Some(half) = box_half_extents(bytes) {
                    let (points, triangles) = cuboid(half);
                    self.add(&points, &triangles, at);
                }
            }
            "bhkSphereShape" => {
                let mut bytes = Bytes::new(bytes);
                if let (Some(_), Some(radius)) = (bytes.u32(), bytes.f32()) {
                    let (points, triangles) = capsule([0.0; 3], [0.0; 3], radius, radius);
                    self.add(&points, &triangles, at);
                }
            }
            "bhkCylinderShape" => {
                if let Some((points, triangles)) = cylinder_of(bytes) {
                    self.add(&points, &triangles, at);
                }
            }
            "bhkCapsuleShape" => {
                if let Some((points, triangles)) = capsule_of(bytes) {
                    self.add(&points, &triangles, at);
                }
            }
            "bhkConvexVerticesShape" => {
                if let Some((points, triangles)) = convex_vertices(bytes) {
                    self.add(&points, &triangles, at);
                }
            }
            "bhkListShape" => {
                let mut bytes = Bytes::new(bytes);
                let Some(count) = bytes.u32() else {
                    return;
                };
                if count > MOST_PARTS {
                    return;
                }
                for _ in 0..count {
                    let Some(child) = bytes.u32().and_then(reference) else {
                        return;
                    };
                    self.shape(child, at, depth + 1);
                }
            }
            "bhkTransformShape" | "bhkConvexTransformShape" => {
                let mut bytes = Bytes::new(bytes);
                let parts = (|| {
                    let child = reference(bytes.u32()?)?;
                    bytes.skip(4 + 4 + 8)?;
                    let mut matrix = [0.0f32; 16];
                    for value in &mut matrix {
                        *value = bytes.f32()?;
                    }
                    Some((child, matrix))
                })();
                if let Some((child, matrix)) = parts {
                    self.shape(child, &matrix_transform(&matrix).within(at), depth + 1);
                }
            }
            "bhkMoppBvTreeShape" => {
                if let Some(child) = Bytes::new(bytes).u32().and_then(reference) {
                    self.shape(child, at, depth + 1);
                }
            }
            "bhkCompressedMeshShape" => {
                // The data is the last of its fields.
                let data = last_reference(bytes).and_then(|data| self.get(data));
                if let Some((_, data)) = data
                    && let Some((points, triangles)) = compressed_mesh(data)
                {
                    self.add(&points, &triangles, at);
                }
            }
            "bhkPackedNiTriStripsShape" => {
                let data = last_reference(bytes).and_then(|data| self.get(data));
                if let Some((_, data)) = data
                    && let Some((points, triangles)) = packed_strips(data)
                {
                    self.add(&points, &triangles, at);
                }
            }
            _ => {}
        }
    }

    /// Adds triangles of points in Havok units, placed at `at`.
    fn add(&mut self, points: &[Point], triangles: &[[u32; 3]], at: &Transform) {
        let Ok(offset) = u32::try_from(self.out.positions.len() / 3) else {
            return;
        };
        let room = MOST_TRIANGLES.saturating_sub(self.out.indices.len() / 3);
        let mut used = HashSet::new();
        let mut taken = Vec::new();
        for triangle in triangles.iter().take(room) {
            if triangle
                .iter()
                .all(|&i| usize::try_from(i).is_ok_and(|i| i < points.len()))
            {
                taken.push(*triangle);
                used.extend(*triangle);
            }
        }
        // Only the points a triangle uses, so a chunk's unused ones do not
        // weigh on the result.
        let mut order: Vec<u32> = used.into_iter().collect();
        order.sort_unstable();
        let mut renumber = std::collections::HashMap::new();
        for (new, old) in order.iter().enumerate() {
            let Some(point) = usize::try_from(*old).ok().and_then(|i| points.get(i)) else {
                continue;
            };
            let Ok(new) = u32::try_from(new) else {
                return;
            };
            renumber.insert(*old, new);
            let scaled = point.map(|value| value * HAVOK_SCALE);
            self.out.positions.extend(at.apply(scaled));
        }
        for triangle in taken {
            let mapped = triangle.map(|i| renumber.get(&i).copied());
            if let [Some(a), Some(b), Some(c)] = mapped {
                self.out
                    .indices
                    .extend([a + offset, b + offset, c + offset]);
            }
        }
    }
}

/// The reference in the last four bytes of a block.
fn last_reference(bytes: &[u8]) -> Option<usize> {
    let tail = bytes.get(bytes.len().checked_sub(4)?..)?;
    reference(u32::from_le_bytes(tail.try_into().ok()?))
}

/// The rotation of a quaternion (x, y, z, w); none if it is not one.
fn quaternion([x, y, z, w]: [f32; 4]) -> [[f32; 3]; 3] {
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if !(0.9..=1.1).contains(&length) {
        return Transform::IDENTITY.rotation;
    }
    let (x, y, z, w) = (x / length, y / length, z / length, w / length);
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

/// The transform of a 4x4 matrix of a transform shape: the rotation in the
/// upper left, the translation (in Havok units) in the fourth column.
/// Havok stores the matrix column by column, so the translation is the
/// thirteenth to fifteenth number (checked against real meshes).
fn matrix_transform(matrix: &[f32; 16]) -> Transform {
    let at = |row: usize, column: usize| matrix.get(column * 4 + row).copied().unwrap_or(0.0);
    let rotation = [
        [at(0, 0), at(0, 1), at(0, 2)],
        [at(1, 0), at(1, 1), at(1, 2)],
        [at(2, 0), at(2, 1), at(2, 2)],
    ];
    Transform {
        rotation,
        translation: [at(0, 3), at(1, 3), at(2, 3)].map(|value| value * HAVOK_SCALE),
        scale: 1.0,
    }
}

/// Half the sides of a box shape, in Havok units.
fn box_half_extents(block: &[u8]) -> Option<Point> {
    let mut bytes = Bytes::new(block);
    bytes.skip(4 + 4 + 8)?; // material, radius, unused
    let half = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    half.iter().all(|&side| side > 0.0).then_some(half)
}

type Mesh = (Vec<Point>, Vec<[u32; 3]>);

/// The eight corners and twelve triangles of a box around the origin.
fn cuboid([x, y, z]: Point) -> Mesh {
    let points = vec![
        [-x, -y, -z],
        [x, -y, -z],
        [x, y, -z],
        [-x, y, -z],
        [-x, -y, z],
        [x, -y, z],
        [x, y, z],
        [-x, y, z],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [1, 2, 6],
        [1, 6, 5],
        [3, 0, 4],
        [3, 4, 7],
    ];
    (points, triangles)
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: Point) -> f32 {
    dot(a, a).sqrt()
}

fn unit(a: Point) -> Option<Point> {
    let length = length(a);
    (length > 1e-9).then(|| a.map(|value| value / length))
}

/// A capsule from `from` to `to`, with the radius of each end, as a mesh;
/// a sphere if the ends are one. Four rings to a cap, eight corners to a
/// ring.
fn capsule(from: Point, to: Point, from_radius: f32, to_radius: f32) -> Mesh {
    const CORNERS: u16 = 8;
    const RINGS: u16 = 4;
    let axis = unit(minus(to, from)).unwrap_or([0.0, 0.0, 1.0]);
    let helper = if axis[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let first = unit(cross(axis, helper)).unwrap_or([1.0, 0.0, 0.0]);
    let second = cross(axis, first);

    // Rings from the tip at `from` to the tip at `to`: where along the
    // axis and how wide.
    let mut rings: Vec<(Point, f32)> = Vec::new();
    for step in 0..=RINGS {
        let angle = -std::f32::consts::FRAC_PI_2 * (1.0 - f32::from(step) / f32::from(RINGS));
        let centre = [
            from[0] + axis[0] * from_radius * angle.sin(),
            from[1] + axis[1] * from_radius * angle.sin(),
            from[2] + axis[2] * from_radius * angle.sin(),
        ];
        rings.push((centre, from_radius * angle.cos()));
    }
    for step in 0..=RINGS {
        let angle = std::f32::consts::FRAC_PI_2 * f32::from(step) / f32::from(RINGS);
        let centre = [
            to[0] + axis[0] * to_radius * angle.sin(),
            to[1] + axis[1] * to_radius * angle.sin(),
            to[2] + axis[2] * to_radius * angle.sin(),
        ];
        rings.push((centre, to_radius * angle.cos()));
    }

    let mut points = Vec::new();
    for (centre, radius) in &rings {
        for corner in 0..CORNERS {
            let turn = std::f32::consts::TAU * f32::from(corner) / f32::from(CORNERS);
            let (sin, cos) = turn.sin_cos();
            points.push([
                centre[0] + radius * (first[0] * cos + second[0] * sin),
                centre[1] + radius * (first[1] * cos + second[1] * sin),
                centre[2] + radius * (first[2] * cos + second[2] * sin),
            ]);
        }
    }
    let mut triangles = Vec::new();
    let ring_count = u32::try_from(rings.len()).unwrap_or(0);
    let corners = u32::from(CORNERS);
    for ring in 0..ring_count.saturating_sub(1) {
        for corner in 0..corners {
            let next = (corner + 1) % corners;
            let a = ring * corners + corner;
            let b = ring * corners + next;
            let c = (ring + 1) * corners + corner;
            let d = (ring + 1) * corners + next;
            triangles.push([a, b, d]);
            triangles.push([a, d, c]);
        }
    }
    // Rings of no width at the tips: their triangles are lines.
    let flat = |triangle: &[u32; 3]| {
        let at = |i: u32| usize::try_from(i).ok().and_then(|i| points.get(i)).copied();
        match (at(triangle[0]), at(triangle[1]), at(triangle[2])) {
            (Some(a), Some(b), Some(c)) => length(cross(minus(b, a), minus(c, a))) < 1e-6,
            _ => true,
        }
    };
    let triangles = triangles
        .into_iter()
        .filter(|triangle| !flat(triangle))
        .collect();
    (points, triangles)
}

/// A capsule shape's mesh.
fn capsule_of(block: &[u8]) -> Option<Mesh> {
    let mut bytes = Bytes::new(block);
    bytes.skip(4 + 4 + 8)?; // material, radius, unused
    let from = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    let from_radius = bytes.f32()?;
    let to = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    let to_radius = bytes.f32()?;
    (from_radius > 0.0 && to_radius > 0.0).then(|| capsule(from, to, from_radius, to_radius))
}

/// A cylinder shape's mesh: eight sides between its two ends.
fn cylinder_of(block: &[u8]) -> Option<Mesh> {
    const SIDES: u16 = 8;
    let mut bytes = Bytes::new(block);
    bytes.skip(4 + 4 + 8)?; // material, radius, unused
    let from = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    bytes.f32()?;
    let to = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    bytes.f32()?;
    let radius = bytes.f32()?;
    if radius <= 0.0 {
        return None;
    }
    let axis = unit(minus(to, from))?;
    let helper = if axis[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let first = unit(cross(axis, helper))?;
    let second = cross(axis, first);
    let around = |turn: f32| {
        let (sin, cos) = turn.sin_cos();
        [
            first[0] * cos + second[0] * sin,
            first[1] * cos + second[1] * sin,
            first[2] * cos + second[2] * sin,
        ]
    };
    let mut points = Vec::new();
    let mut normals = vec![axis, axis.map(|value| -value)];
    for end in [from, to] {
        for side in 0..SIDES {
            let turn = std::f32::consts::TAU * f32::from(side) / f32::from(SIDES);
            let direction = around(turn);
            points.push([
                end[0] + radius * direction[0],
                end[1] + radius * direction[1],
                end[2] + radius * direction[2],
            ]);
        }
    }
    for side in 0..SIDES {
        let turn = std::f32::consts::TAU * (f32::from(side) + 0.5) / f32::from(SIDES);
        normals.push(around(turn));
    }
    hull(&points, &normals)
}

/// A convex hull as a mesh, from its corners and the normals of its faces.
fn convex_vertices(block: &[u8]) -> Option<Mesh> {
    let mut bytes = Bytes::new(block);
    bytes.skip(4 + 4 + 12 + 12)?; // material, radius, two properties
    let count = usize::try_from(bytes.u32()?).ok()?;
    let mut points = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 65_536 {
        return None;
    }
    for _ in 0..count {
        let point = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
        bytes.f32()?;
        points.push(point);
    }
    let mut normals = Vec::new();
    if let Some(count) = bytes.u32().and_then(|count| usize::try_from(count).ok()) {
        // More than the cap is damage: reading on would start at the wrong place.
        if count > 65_536 {
            return None;
        }
        for _ in 0..count {
            let (Some(x), Some(y), Some(z), Some(_)) =
                (bytes.f32(), bytes.f32(), bytes.f32(), bytes.f32())
            else {
                break;
            };
            normals.push([x, y, z]);
        }
    }
    hull(&points, &normals)
}

/// The faces of the convex shape with `points` as corners: the corners
/// that lie farthest along each normal form a face. Without usable
/// normals, faces are found among the corners themselves, if there are not
/// too many; else the box around them stands for the shape.
fn hull(points: &[Point], normals: &[Point]) -> Option<Mesh> {
    if points.len() < 4 {
        return None;
    }
    let mut faces: HashSet<Vec<usize>> = HashSet::new();
    let mut triangles = Vec::new();
    let mut face = |normal: Point, points: &[Point], triangles: &mut Vec<[u32; 3]>| {
        let Some(normal) = unit(normal) else {
            return;
        };
        let best = points
            .iter()
            .map(|&point| dot(point, normal))
            .fold(f32::MIN, f32::max);
        let on: Vec<usize> = points
            .iter()
            .enumerate()
            .filter(|(_, point)| dot(**point, normal) >= best - 1e-3)
            .map(|(index, _)| index)
            .collect();
        if on.len() < 3 || !faces.insert(on.clone()) {
            return;
        }
        fan(&on, points, normal, triangles);
    };
    for &normal in normals {
        face(normal, points, &mut triangles);
    }
    if triangles.is_empty() {
        if points.len() > MOST_HULL_POINTS {
            let (min, max) = bounds(points)?;
            return Some(cuboid_between(min, max));
        }
        for (i, &a) in points.iter().enumerate() {
            for (j, &b) in points.iter().enumerate().skip(i + 1) {
                for &c in points.iter().skip(j + 1) {
                    let Some(normal) = unit(cross(minus(b, a), minus(c, a))) else {
                        continue;
                    };
                    let level = dot(a, normal);
                    let above = points.iter().any(|&p| dot(p, normal) > level + 1e-3);
                    let below = points.iter().any(|&p| dot(p, normal) < level - 1e-3);
                    if above && below {
                        continue;
                    }
                    // Point the normal out of the shape.
                    let normal = if above { normal.map(|v| -v) } else { normal };
                    face(normal, points, &mut triangles);
                }
            }
        }
    }
    (!triangles.is_empty()).then(|| (points.to_vec(), triangles))
}

/// The corners (by number in `points`) of one face, laid out as a fan
/// around their middle and turned to face along `normal`.
fn fan(on: &[usize], points: &[Point], normal: Point, triangles: &mut Vec<[u32; 3]>) {
    let corners: Vec<(usize, Point)> = on
        .iter()
        .filter_map(|&index| Some((index, *points.get(index)?)))
        .collect();
    let count = f32::from(u16::try_from(corners.len()).unwrap_or(u16::MAX));
    let middle = corners.iter().fold([0.0; 3], |sum, (_, p)| {
        [
            sum[0] + p[0] / count,
            sum[1] + p[1] / count,
            sum[2] + p[2] / count,
        ]
    });
    let helper = if normal[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let Some(first) = unit(cross(normal, helper)) else {
        return;
    };
    let second = cross(normal, first);
    let mut ordered: Vec<(f32, usize)> = corners
        .iter()
        .map(|(index, point)| {
            let offset = minus(*point, middle);
            (dot(offset, second).atan2(dot(offset, first)), *index)
        })
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some(&(_, start)) = ordered.first() else {
        return;
    };
    for pair in ordered.windows(2).skip(1) {
        let [(_, b), (_, c)] = [pair.first().copied(), pair.get(1).copied()]
            .map(|corner| corner.unwrap_or((0.0, start)));
        let (Ok(a), Ok(b), Ok(c)) = (u32::try_from(start), u32::try_from(b), u32::try_from(c))
        else {
            continue;
        };
        triangles.push([a, b, c]);
    }
    // The fan runs counter-clockwise seen along the normal: that faces out.
    let facing = |triangle: &[u32; 3]| {
        let at = |i: u32| usize::try_from(i).ok().and_then(|i| points.get(i)).copied();
        match (at(triangle[0]), at(triangle[1]), at(triangle[2])) {
            (Some(a), Some(b), Some(c)) => dot(cross(minus(b, a), minus(c, a)), normal),
            _ => 0.0,
        }
    };
    let from = triangles
        .len()
        .saturating_sub(corners.len().saturating_sub(2));
    if let Some(added) = triangles.get_mut(from..) {
        for triangle in added {
            if facing(triangle) < 0.0 {
                triangle.swap(1, 2);
            }
        }
    }
}

fn bounds(points: &[Point]) -> Option<(Point, Point)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(min, max), p| {
        (
            [min[0].min(p[0]), min[1].min(p[1]), min[2].min(p[2])],
            [max[0].max(p[0]), max[1].max(p[1]), max[2].max(p[2])],
        )
    }))
}

fn cuboid_between(min: Point, max: Point) -> Mesh {
    let half = [
        (max[0] - min[0]) / 2.0,
        (max[1] - min[1]) / 2.0,
        (max[2] - min[2]) / 2.0,
    ];
    let middle = [
        f32::midpoint(max[0], min[0]),
        f32::midpoint(max[1], min[1]),
        f32::midpoint(max[2], min[2]),
    ];
    let (points, triangles) = cuboid(half);
    let points = points
        .into_iter()
        .map(|p| [p[0] + middle[0], p[1] + middle[1], p[2] + middle[2]])
        .collect();
    (points, triangles)
}

/// A transform of a compressed mesh's chunk: rotation, translation.
struct ChunkTransform {
    translation: Point,
    rotation: [[f32; 3]; 3],
}

/// The triangles of a `bhkCompressedMeshShapeData`: the big ones, kept
/// as they are, and the chunks, whose points are stored in thousandths
/// from the chunk's own origin.
fn compressed_mesh(block: &[u8]) -> Option<Mesh> {
    let mut bytes = Bytes::new(block);
    // Bit widths and masks of the indices, the error, the bounds.
    bytes.skip(4 * 4 + 4 + 16 + 16)?;
    bytes.skip(2)?; // welding and material type
    // Three lists of materials of 32, 16 and 8 bits.
    for _ in 0..3 {
        let count = usize::try_from(bytes.u32()?).ok()?;
        bytes.skip(count.checked_mul(4)?)?;
    }
    let materials = usize::try_from(bytes.u32()?).ok()?;
    bytes.skip(materials.checked_mul(8)?)?;
    let named = usize::try_from(bytes.u32()?).ok()?;
    if named != 0 {
        return None;
    }
    let count = usize::try_from(bytes.u32()?).ok()?;
    let mut transforms = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 65_536 {
        return None;
    }
    for _ in 0..count {
        let translation = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
        bytes.f32()?;
        let rotation = quaternion([bytes.f32()?, bytes.f32()?, bytes.f32()?, bytes.f32()?]);
        transforms.push(ChunkTransform {
            translation,
            rotation,
        });
    }

    let mut points: Vec<Point> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();

    let count = usize::try_from(bytes.u32()?).ok()?;
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 4_000_000 {
        return None;
    }
    for _ in 0..count {
        let point = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
        bytes.f32()?;
        points.push(point);
    }
    let big_points = u32::try_from(points.len()).ok()?;
    let count = usize::try_from(bytes.u32()?).ok()?;
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 4_000_000 {
        return None;
    }
    for _ in 0..count {
        let corners = [
            u32::from(bytes.u16()?),
            u32::from(bytes.u16()?),
            u32::from(bytes.u16()?),
        ];
        bytes.skip(4 + 2)?; // material, welding
        if corners.iter().all(|&corner| corner < big_points) {
            triangles.push(corners);
        }
    }

    let chunks = usize::try_from(bytes.u32()?).ok()?;
    // More than the cap is damage: reading on would start at the wrong place.
    if chunks > 1_000_000 {
        return None;
    }
    for _ in 0..chunks {
        // A chunk that cannot be read makes the whole mesh unknown: a part
        // of it would look complete.
        chunk(&mut bytes, &transforms, &mut points, &mut triangles)?;
    }
    (!triangles.is_empty()).then_some((points, triangles))
}

/// One chunk of a compressed mesh: its points and triangles are added.
fn chunk(
    bytes: &mut Bytes<'_>,
    transforms: &[ChunkTransform],
    points: &mut Vec<Point>,
    triangles: &mut Vec<[u32; 3]>,
) -> Option<()> {
    let origin = [bytes.f32()?, bytes.f32()?, bytes.f32()?];
    bytes.f32()?;
    bytes.skip(4 + 2)?; // material, reference
    let transform = usize::from(bytes.u16()?);
    let values = usize::try_from(bytes.u32()?).ok()?;
    let mut stored = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if values > 1 << 22 {
        return None;
    }
    for _ in 0..values {
        stored.push(f32::from(bytes.u16()?) / 1000.0);
    }
    let count = usize::try_from(bytes.u32()?).ok()?;
    let mut indices = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 1 << 22 {
        return None;
    }
    for _ in 0..count {
        indices.push(u32::from(bytes.u16()?));
    }
    let count = usize::try_from(bytes.u32()?).ok()?;
    let mut strips = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 1 << 20 {
        return None;
    }
    for _ in 0..count {
        strips.push(usize::from(bytes.u16()?));
    }
    let count = usize::try_from(bytes.u32()?).ok()?;
    bytes.skip(count.checked_mul(2)?)?; // welding

    // A chunk without its transform would land in the wrong place: leave it
    // out, the next one starts after its data.
    let Some(placed) = transforms.get(transform) else {
        return Some(());
    };
    let base = u32::try_from(points.len()).ok()?;
    let mut chunk_points = 0u32;
    for corner in stored.as_chunks::<3>().0 {
        let mut point = [
            corner[0] + origin[0],
            corner[1] + origin[1],
            corner[2] + origin[2],
        ];
        let [first, second, third] = placed.rotation;
        point = [
            dot(first, point) + placed.translation[0],
            dot(second, point) + placed.translation[1],
            dot(third, point) + placed.translation[2],
        ];
        points.push(point);
        chunk_points += 1;
    }
    let mut triangle = |a: u32, b: u32, c: u32| {
        if a < chunk_points && b < chunk_points && c < chunk_points {
            triangles.push([base + a, base + b, base + c]);
        }
    };
    let mut next = 0usize;
    for strip in strips {
        let end = next.checked_add(strip)?;
        let part = indices.get(next..end).unwrap_or_default();
        for (step, corners) in part.windows(3).enumerate() {
            if let [a, b, c] = *corners {
                if step % 2 == 0 {
                    triangle(a, b, c);
                } else {
                    triangle(b, a, c);
                }
            }
        }
        next = end;
    }
    for corners in indices.get(next..).unwrap_or_default().as_chunks::<3>().0 {
        let [a, b, c] = *corners;
        triangle(a, b, c);
    }
    Some(())
}

/// The triangles of a `hkPackedNiTriStripsData`.
fn packed_strips(block: &[u8]) -> Option<Mesh> {
    let mut bytes = Bytes::new(block);
    let count = usize::try_from(bytes.u32()?).ok()?;
    let mut triangles = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 4_000_000 {
        return None;
    }
    for _ in 0..count {
        triangles.push([
            u32::from(bytes.u16()?),
            u32::from(bytes.u16()?),
            u32::from(bytes.u16()?),
        ]);
        bytes.u16()?; // welding
    }
    let count = usize::try_from(bytes.u32()?).ok()?;
    // Skyrim's data says whether the points are stored as half floats.
    let compressed = bytes.u8()? != 0;
    let mut points = Vec::new();
    // More than the cap is damage: reading on would start at the wrong place.
    if count > 4_000_000 {
        return None;
    }
    for _ in 0..count {
        points.push(if compressed {
            [half(bytes.u16()?), half(bytes.u16()?), half(bytes.u16()?)]
        } else {
            [bytes.f32()?, bytes.f32()?, bytes.f32()?]
        });
    }
    (!triangles.is_empty()).then_some((points, triangles))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::fixture::collision::{body, box_shape, collision_object, f, nif, node, u};

    fn bounds_of(collision: &Collision) -> (Point, Point) {
        let points: Vec<Point> = collision.positions.as_chunks::<3>().0.to_vec();
        bounds(&points).unwrap()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// A mesh with the root (0) -> a node at ten units (1) -> collision
    /// object (2) -> body (3) -> `shapes` (4, and on).
    fn with_shape(layer: u8, body_kind: &str, shapes: Vec<(&str, Vec<u8>)>) -> Vec<u8> {
        let mut blocks = vec![
            ("NiNode", node([0.0; 3], -1, &[1])),
            ("NiNode", node([10.0, 0.0, 0.0], 2, &[])),
            ("bhkCollisionObject", collision_object(3)),
            (body_kind, body(4, layer, [0.0, 0.0, 0.0])),
        ];
        blocks.extend(shapes);
        nif(&blocks)
    }

    #[test]
    fn a_box_becomes_twelve_triangles_in_game_units_at_its_node() {
        let mesh = with_shape(
            1,
            "bhkRigidBody",
            vec![("bhkBoxShape", box_shape([1.0, 2.0, 0.5]))],
        );
        let found = collision(&mesh).unwrap();
        assert_eq!(found.indices.len(), 36);
        assert_eq!(found.bodies, 1);
        let (min, max) = bounds_of(&found);
        assert!(close(min[0], 10.0 - HAVOK_SCALE));
        assert!(close(max[1], 2.0 * HAVOK_SCALE));
        assert!(close(max[2], 0.5 * HAVOK_SCALE));
        assert!(
            found
                .indices
                .iter()
                .all(|&i| usize::try_from(i).unwrap() < found.positions.len() / 3)
        );
    }

    #[test]
    fn a_body_with_transform_is_moved_and_a_plain_one_is_not() {
        let place = |kind: &str| {
            let blocks = vec![
                ("NiNode", node([0.0; 3], 1, &[])),
                ("bhkCollisionObject", collision_object(2)),
                (kind, body(3, 1, [1.0, 0.0, 0.0])),
                ("bhkBoxShape", box_shape([0.5, 0.5, 0.5])),
            ];
            bounds_of(&collision(&nif(&blocks)).unwrap())
        };
        assert!(close(place("bhkRigidBodyT").0[0], 0.5 * HAVOK_SCALE));
        assert!(close(place("bhkRigidBody").0[0], -0.5 * HAVOK_SCALE));
    }

    #[test]
    fn triggers_leave_no_collision() {
        let mesh = with_shape(
            12,
            "bhkRigidBody",
            vec![("bhkBoxShape", box_shape([1.0; 3]))],
        );
        assert!(collision(&mesh).unwrap().is_empty());
    }

    #[test]
    fn a_transform_matrix_is_read_column_by_column() {
        // A quarter turn about the vertical, then three, four and five
        // units along the axes.
        let matrix = [
            0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 3.0, 4.0, 5.0, 1.0,
        ];
        let placed = matrix_transform(&matrix);
        assert_eq!(placed.rotation[1][0], 1.0);
        assert_eq!(placed.rotation[0][1], -1.0);
        assert!(close(placed.translation[0], 3.0 * HAVOK_SCALE));
        assert!(close(placed.translation[1], 4.0 * HAVOK_SCALE));
        assert!(close(placed.translation[2], 5.0 * HAVOK_SCALE));
    }

    #[test]
    fn lists_and_transformed_shapes_are_followed() {
        let mut list = u(&[2]);
        list.extend(5i32.to_le_bytes());
        list.extend(6i32.to_le_bytes());
        list.extend([0u8; 40]);
        // A transform shape lifting a sphere by one metre.
        let mut transform = 7i32.to_le_bytes().to_vec();
        transform.extend([0u8; 16]);
        transform.extend(f(&[
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0,
        ]));
        let mut sphere = u(&[0]);
        sphere.extend(f(&[0.5]));
        let mesh = with_shape(
            1,
            "bhkRigidBody",
            vec![
                ("bhkListShape", list),
                ("bhkBoxShape", box_shape([1.0, 1.0, 1.0])),
                ("bhkTransformShape", transform),
                ("bhkSphereShape", sphere),
            ],
        );
        let found = collision(&mesh).unwrap();
        // 12 for the box, and the sphere's own.
        assert!(found.indices.len() / 3 > 12);
        let (_, max) = bounds_of(&found);
        // The sphere reaches 1.5 metres up; the box 1.
        assert!(close(max[2], 1.5 * HAVOK_SCALE));
    }

    #[test]
    fn a_cylinder_has_sides_and_two_ends() {
        let mut cylinder = u(&[0]);
        cylinder.extend(f(&[0.0]));
        cylinder.extend([0u8; 8]);
        cylinder.extend(f(&[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.5, 0.0, 0.0, 0.0,
        ]));
        let mesh = with_shape(1, "bhkRigidBody", vec![("bhkCylinderShape", cylinder)]);
        let found = collision(&mesh).unwrap();
        // Eight sides of two triangles, and two ends of six.
        assert_eq!(found.indices.len() / 3, 8 * 2 + 2 * 6);
        let (min, max) = bounds_of(&found);
        assert!(close(min[2], 0.0));
        assert!(close(max[2], 2.0 * HAVOK_SCALE));
        assert!(close(max[1], 0.5 * HAVOK_SCALE));
    }
    #[test]
    fn a_capsule_runs_between_its_ends() {
        let mut capsule = u(&[0]);
        capsule.extend(f(&[0.0]));
        capsule.extend([0u8; 8]);
        capsule.extend(f(&[0.0, 0.0, -1.0, 0.25, 0.0, 0.0, 1.0, 0.25]));
        let mesh = with_shape(1, "bhkRigidBody", vec![("bhkCapsuleShape", capsule)]);
        let found = collision(&mesh).unwrap();
        let (min, max) = bounds_of(&found);
        assert!(close(min[2], -1.25 * HAVOK_SCALE));
        assert!(close(max[2], 1.25 * HAVOK_SCALE));
    }

    fn convex(points: &[[f32; 3]], normals: &[[f32; 3]]) -> Vec<u8> {
        let mut block = u(&[0]);
        block.extend(f(&[0.0]));
        block.extend([0u8; 24]);
        block.extend(u(&[u32::try_from(points.len()).unwrap()]));
        for p in points {
            block.extend(f(&[p[0], p[1], p[2], 0.0]));
        }
        block.extend(u(&[u32::try_from(normals.len()).unwrap()]));
        for n in normals {
            block.extend(f(&[n[0], n[1], n[2], 0.0]));
        }
        block
    }

    fn cube() -> Vec<[f32; 3]> {
        cuboid([1.0, 1.0, 1.0]).0
    }

    #[test]
    fn a_convex_hull_is_built_from_its_normals_or_its_corners() {
        let normals = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
        ];
        for normals in [&normals[..], &[]] {
            let mesh = with_shape(
                1,
                "bhkRigidBody",
                vec![("bhkConvexVerticesShape", convex(&cube(), normals))],
            );
            let found = collision(&mesh).unwrap();
            // Six faces of two triangles.
            assert_eq!(found.indices.len() / 3, 12, "{}", normals.len());
        }
    }

    /// A compressed mesh with one big triangle and one readable chunk of
    /// two triangles, which says it has `chunks` chunks.
    fn compressed_data(chunks: u32) -> Vec<u8> {
        let mut data = u(&[0, 0, 0, 0]);
        data.extend(f(&[0.0]));
        data.extend(f(&[0.0; 8]));
        data.extend([0u8; 2]);
        data.extend(u(&[0, 0, 0, 0, 0])); // materials of 32, 16, 8; chunk; named
        data.extend(u(&[1])); // transforms: one, the identity
        data.extend(f(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]));
        data.extend(u(&[3])); // big points
        data.extend(f(&[
            0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0,
        ]));
        data.extend(u(&[1])); // big triangles
        data.extend([0, 0, 1, 0, 2, 0]);
        data.extend([0u8; 6]);
        data.extend(u(&[chunks]));
        data.extend(f(&[2.0, 0.0, 0.0, 0.0]));
        data.extend(u(&[0]));
        data.extend([0u8; 2]);
        data.extend(0u16.to_le_bytes());
        data.extend(u(&[12])); // four points, in thousandths
        for value in [0u16, 0, 0, 1000, 0, 0, 0, 1000, 0, 1000, 1000, 0] {
            data.extend(value.to_le_bytes());
        }
        data.extend(u(&[4])); // indices: a strip of four
        for value in [0u16, 1, 2, 3] {
            data.extend(value.to_le_bytes());
        }
        data.extend(u(&[1, 4])); // one strip of four
        data.extend(u(&[0]));
        data
    }

    fn compressed_mesh_of(data: Vec<u8>) -> Vec<u8> {
        // The shape: a MOPP tree around the compressed mesh.
        let mut mopp = 5i32.to_le_bytes().to_vec();
        mopp.extend([0u8; 20]);
        let mut shape = vec![0u8; 52];
        shape.extend(6i32.to_le_bytes());
        with_shape(
            1,
            "bhkRigidBody",
            vec![
                ("bhkMoppBvTreeShape", mopp),
                ("bhkCompressedMeshShape", shape),
                ("bhkCompressedMeshShapeData", data),
            ],
        )
    }

    #[test]
    fn a_chunk_that_cannot_be_read_makes_the_mesh_unknown() {
        // Two chunks are announced, the second is not there: a part of the
        // mesh would look complete.
        let mesh = compressed_mesh_of(compressed_data(2));
        assert_eq!(collision(&mesh).unwrap().indices, [] as [u32; 0]);
    }

    #[test]
    fn a_chunk_without_its_transform_is_left_out() {
        let mut data = compressed_data(1);
        // The one transform is announced as none: 4 + 32 bytes of it go.
        let at = 4 * 4 + 4 + 32 + 2 + 4 * 5;
        data.splice(at..at + 4 + 32, u(&[0]));
        let found = collision(&compressed_mesh_of(data)).unwrap();
        // Only the big triangle.
        assert_eq!(found.indices.len() / 3, 1);
    }

    #[test]
    fn a_compressed_mesh_gives_its_big_and_chunk_triangles() {
        let mesh = compressed_mesh_of(compressed_data(1));
        let found = collision(&mesh).unwrap();
        // One big triangle and two from the strip.
        assert_eq!(found.indices.len() / 3, 3);
        let (min, max) = bounds_of(&found);
        assert!(close(min[0], 10.0));
        assert!(close(max[0], 10.0 + 3.0 * HAVOK_SCALE));
    }

    #[test]
    fn packed_triangle_strips_are_read() {
        let mut data = u(&[1]);
        for value in [0u16, 1, 2, 0] {
            data.extend(value.to_le_bytes());
        }
        data.extend(u(&[3]));
        data.push(0);
        data.extend(f(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]));
        let mut shape = vec![0u8; 20];
        shape.extend(5i32.to_le_bytes());
        let mesh = with_shape(
            1,
            "bhkRigidBody",
            vec![
                ("bhkPackedNiTriStripsShape", shape),
                ("hkPackedNiTriStripsData", data),
            ],
        );
        // The shape is block 3, its data block 4.
        let found = collision(&mesh).unwrap();
        assert_eq!(found.indices.len(), 3);
    }

    #[test]
    fn a_mesh_without_collision_has_none_and_other_data_is_refused() {
        let mesh = nif(&[("NiNode", node([0.0; 3], -1, &[]))]);
        assert!(collision(&mesh).unwrap().is_empty());
        assert_eq!(collision(b"no mesh").unwrap_err(), NifError::NotAMesh);
    }

    proptest! {
        #[test]
        fn never_panics_on_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..1024)) {
            let _ = collision(&data);
        }

        #[test]
        fn never_panics_on_a_damaged_mesh(
            at in 0usize..400,
            value in any::<u8>(),
            cut in 0usize..400,
        ) {
            let mut mesh = with_shape(
                1,
                "bhkRigidBodyT",
                vec![("bhkBoxShape", box_shape([1.0; 3]))],
            );
            if let Some(byte) = mesh.get_mut(at) {
                *byte = value;
            }
            mesh.truncate(mesh.len().saturating_sub(cut));
            let _ = collision(&mesh);
        }

        #[test]
        fn the_blocks_never_panic_on_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = compressed_mesh(&data);
            let _ = packed_strips(&data);
            let _ = convex_vertices(&data);
            let _ = capsule_of(&data);
            let _ = box_half_extents(&data);
        }
    }
}

/// Reads real meshes and says what their collision comes to. Only reads.
///
/// Run with `MALLET_PROBE_MESHES` set to a folder of meshes (and, for one
/// of Skyrim's archives, `MALLET_PROBE_BSA`):
/// `cargo test -p mallet-formats-bethesda --lib probe -- --ignored --nocapture`.
#[cfg(test)]
mod probe {
    use std::io::{Read, Seek, SeekFrom};
    use std::path::{Path, PathBuf};

    use super::collision;
    use crate::bsa;
    use crate::nif_geometry::shapes;

    fn files(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in read.flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, found);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("nif"))
            {
                found.push(path);
            }
        }
    }

    fn bounds(positions: &[f32]) -> Option<([f32; 3], [f32; 3])> {
        let mut points = positions.as_chunks::<3>().0.iter();
        let first = points.next()?;
        let mut min = [first[0], first[1], first[2]];
        let mut max = min;
        for p in points {
            for i in 0..3 {
                min[i] = min[i].min(p[i]);
                max[i] = max[i].max(p[i]);
            }
        }
        Some((min, max))
    }

    fn report(name: &str, data: &[u8], totals: &mut [usize; 4]) {
        totals[0] += 1;
        let Ok(found) = collision(data) else {
            return;
        };
        if found.is_empty() {
            let kinds = crate::nif::block_kinds(data).unwrap_or_default();
            if kinds.iter().any(|k| k == "bhkCollisionObject") {
                println!(
                    "NO TRIANGLES {name}: {:?}",
                    kinds
                        .iter()
                        .filter(|k| k.starts_with("bhk"))
                        .collect::<std::collections::BTreeSet<_>>()
                );
            }
            return;
        }
        totals[1] += 1;
        totals[2] += found.indices.len() / 3;
        let visible: Vec<f32> = shapes(data)
            .unwrap_or_default()
            .iter()
            .flat_map(|s| s.positions.clone())
            .collect();
        let (c, v) = (bounds(&found.positions), bounds(&visible));
        let kinds = crate::nif::block_kinds(data).unwrap_or_default();
        let moved: std::collections::BTreeSet<&str> = kinds
            .iter()
            .map(String::as_str)
            .filter(|k| {
                matches!(
                    *k,
                    "bhkRigidBodyT" | "bhkTransformShape" | "bhkConvexTransformShape"
                )
            })
            .collect();
        if !moved.is_empty()
            && let (Some((cmin, cmax)), Some((vmin, vmax))) = (c, v)
        {
            let centre = |a: [f32; 3], b: [f32; 3]| [0, 1, 2].map(|i| f32::midpoint(a[i], b[i]));
            let (cc, vc) = (centre(cmin, cmax), centre(vmin, vmax));
            let gap = [0, 1, 2].map(|i| cc[i] - vc[i]);
            println!("MOVED {name} {moved:?}: collision centre minus visible centre {gap:?}");
        }
        if totals[1] <= 40 {
            println!(
                "{name}: {} bodies, {} triangles\n    collision {c:?}\n    visible   {v:?}",
                found.bodies,
                found.indices.len() / 3
            );
        }
        if let (Some((cmin, cmax)), Some((vmin, vmax))) = (c, v) {
            // Collision of a wall should lie about where the wall is.
            let off = (0..3).any(|i| {
                cmin[i] < vmin[i] - 0.5 * (vmax[i] - vmin[i]).max(100.0)
                    || cmax[i] > vmax[i] + 0.5 * (vmax[i] - vmin[i]).max(100.0)
            });
            if off {
                totals[3] += 1;
                println!("    ^ lies outside the visible model");
            }
        }
    }

    #[test]
    #[ignore = "reads the real setup"]
    fn real_meshes() {
        let mut totals = [0usize; 4];
        if let Ok(dir) = std::env::var("MALLET_PROBE_MESHES") {
            let mut all = Vec::new();
            files(Path::new(&dir), &mut all);
            all.sort();
            let step = (all.len() / 400).max(1);
            for path in all.iter().step_by(step) {
                if let Ok(data) = std::fs::read(path) {
                    report(&path.display().to_string(), &data, &mut totals);
                }
            }
        }
        if let Ok(path) = std::env::var("MALLET_PROBE_BSA") {
            let mut file = std::fs::File::open(&path).unwrap();
            let mut head = vec![0u8; bsa::HEADER_LEN];
            file.read_exact(&mut head).unwrap();
            let len = usize::try_from(bsa::listing_len(&head).unwrap()).unwrap();
            let mut listing = vec![0u8; len];
            file.seek(SeekFrom::Start(0)).unwrap();
            file.read_exact(&mut listing).unwrap();
            let directory = bsa::parse_directory(&listing).unwrap();
            let wanted = [
                "architecture",
                "dungeons",
                "furniture",
                "clutter",
                "plants",
                "landscape",
            ];
            let mut taken = 0usize;
            for entry in &directory.entries {
                let lower = entry.path.to_ascii_lowercase();
                if !std::path::Path::new(&lower)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("nif"))
                    || !wanted.iter().any(|w| lower.contains(w))
                {
                    continue;
                }
                taken += 1;
                if !taken.is_multiple_of(25) {
                    continue;
                }
                file.seek(SeekFrom::Start(u64::from(entry.offset))).unwrap();
                let mut stored = vec![0u8; usize::try_from(entry.size).unwrap()];
                file.read_exact(&mut stored).unwrap();
                if let Ok(data) = bsa::unpack(&stored, entry, &directory) {
                    report(&lower, &data, &mut totals);
                }
            }
        }
        println!(
            "meshes {}, with collision {}, collision triangles {}, outside the visible model {}",
            totals[0], totals[1], totals[2], totals[3]
        );
    }
}
