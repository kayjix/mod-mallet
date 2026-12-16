//! Boxes and turns in the world, for the search of a free place.

/// A point or a direction, in game units.
pub(super) type Vec3 = [f64; 3];

/// A turn, as three rows.
pub(super) type Mat3 = [Vec3; 3];

pub(super) fn plus(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax + bx, ay + by, az + bz]
}

pub(super) fn minus(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax - bx, ay - by, az - bz]
}

pub(super) fn scaled(a: Vec3, factor: f64) -> Vec3 {
    let [x, y, z] = a;
    [x * factor, y * factor, z * factor]
}

pub(super) fn dot(a: Vec3, b: Vec3) -> f64 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    ax * bx + ay * by + az * bz
}

pub(super) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

pub(super) fn lower(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax.min(bx), ay.min(by), az.min(bz)]
}

pub(super) fn upper(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (a, b);
    [ax.max(bx), ay.max(by), az.max(bz)]
}

/// `matrix` applied to `v`.
pub(super) fn apply(matrix: &Mat3, v: Vec3) -> Vec3 {
    let [a, b, c] = *matrix;
    [dot(a, v), dot(b, v), dot(c, v)]
}

/// `a` after `b`: the product of two turns.
pub(super) fn times(a: &Mat3, b: &Mat3) -> Mat3 {
    let [[a00, a01, a02], [a10, a11, a12], [a20, a21, a22]] = *a;
    let [[b00, b01, b02], [b10, b11, b12], [b20, b21, b22]] = *b;
    [
        [
            a00 * b00 + a01 * b10 + a02 * b20,
            a00 * b01 + a01 * b11 + a02 * b21,
            a00 * b02 + a01 * b12 + a02 * b22,
        ],
        [
            a10 * b00 + a11 * b10 + a12 * b20,
            a10 * b01 + a11 * b11 + a12 * b21,
            a10 * b02 + a11 * b12 + a12 * b22,
        ],
        [
            a20 * b00 + a21 * b10 + a22 * b20,
            a20 * b01 + a21 * b11 + a22 * b21,
            a20 * b02 + a21 * b12 + a22 * b22,
        ],
    ]
}

/// The columns of a turn: where the world's axes go.
pub(super) fn columns(matrix: &Mat3) -> [Vec3; 3] {
    let [[a00, a01, a02], [a10, a11, a12], [a20, a21, a22]] = *matrix;
    [[a00, a10, a20], [a01, a11, a21], [a02, a12, a22]]
}

/// The turn of an object placed with the angles `x`, `y` and `z`, in
/// radians. The game turns clockwise about each axis of the world, first
/// about z, then y, then x (the same as the scan's boxes).
pub(super) fn placed(x: f64, y: f64, z: f64) -> Mat3 {
    let about_x = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        [[1.0, 0.0, 0.0], [0.0, cos, -sin], [0.0, sin, cos]]
    };
    let about_y = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        [[cos, 0.0, sin], [0.0, 1.0, 0.0], [-sin, 0.0, cos]]
    };
    let about_z = |angle: f64| {
        let (sin, cos) = angle.sin_cos();
        [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]]
    };
    times(&times(&about_x(-x), &about_y(-y)), &about_z(-z))
}

/// A turn by `degrees` about the upright axis, clockwise seen from above,
/// the way the game and the moves count.
pub(super) fn turned(degrees: f64) -> Mat3 {
    let (sin, cos) = (-degrees.to_radians()).sin_cos();
    [[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]]
}

/// A box turned in the world.
#[derive(Debug, Clone, Copy)]
pub(super) struct Obb {
    pub(super) centre: Vec3,
    /// Where the box's own axes point.
    pub(super) axes: [Vec3; 3],
    /// Half its size along each of its axes.
    pub(super) half: Vec3,
}

impl Obb {
    /// The box between the corners `min` and `max` of a model, scaled by
    /// `scale`, placed at `position` and turned by `rotation`.
    pub(super) fn of(position: Vec3, rotation: &Mat3, scale: f64, min: Vec3, max: Vec3) -> Self {
        let middle = scaled(plus(min, max), 0.5 * scale);
        let [hx, hy, hz] = scaled(minus(max, min), 0.5 * scale);
        Self {
            centre: plus(position, apply(rotation, middle)),
            axes: columns(rotation),
            half: [hx.abs(), hy.abs(), hz.abs()],
        }
    }

    /// The same box after the object it belongs to was turned by `turn`
    /// about the upright axis through `pivot`, then shifted by `shift`.
    pub(super) fn moved(&self, turn: &Mat3, pivot: Vec3, shift: Vec3) -> Self {
        let carry = |point: Vec3| plus(plus(pivot, apply(turn, minus(point, pivot))), shift);
        let [x, y, z] = self.axes;
        Self {
            centre: carry(self.centre),
            axes: [apply(turn, x), apply(turn, y), apply(turn, z)],
            half: self.half,
        }
    }

    /// The box grown by `sideways` on each side and by `up` upwards.
    pub(super) fn grown(&self, sideways: f64, up: f64) -> Self {
        let [hx, hy, hz] = self.half;
        let [cx, cy, cz] = self.centre;
        Self {
            centre: [cx, cy, cz + up / 2.0],
            axes: self.axes,
            half: [hx + sideways, hy + sideways, hz + up / 2.0],
        }
    }

    /// The box around the box, in the world.
    pub(super) fn bounds(&self) -> (Vec3, Vec3) {
        let [x, y, z] = self.axes;
        let [hx, hy, hz] = self.half;
        let reach =
            |pick: fn(Vec3) -> f64| pick(x).abs() * hx + pick(y).abs() * hy + pick(z).abs() * hz;
        let extent = [reach(|v| v[0]), reach(|v| v[1]), reach(|v| v[2])];
        (minus(self.centre, extent), plus(self.centre, extent))
    }

    /// How deep two boxes stand in each other: the least overlap over the
    /// axes that can tell them apart. Zero or less where they are apart.
    pub(super) fn depth(&self, other: &Self) -> f64 {
        let between = minus(other.centre, self.centre);
        let mut least: Option<f64> = None;
        let mut directions: Vec<Vec3> = Vec::with_capacity(15);
        directions.extend(self.axes);
        directions.extend(other.axes);
        for a in self.axes {
            for b in other.axes {
                directions.push(cross(a, b));
            }
        }
        for direction in directions {
            let norm = dot(direction, direction).sqrt();
            if norm < 1e-6 {
                continue;
            }
            let axis = scaled(direction, 1.0 / norm);
            let radius = |obb: &Self| {
                let [x, y, z] = obb.axes;
                let [hx, hy, hz] = obb.half;
                dot(axis, x).abs() * hx + dot(axis, y).abs() * hy + dot(axis, z).abs() * hz
            };
            let overlap = radius(self) + radius(other) - dot(axis, between).abs();
            if overlap <= 0.0 {
                return overlap;
            }
            least = Some(least.map_or(overlap, |known| known.min(overlap)));
        }
        least.unwrap_or(0.0)
    }

    /// The bottom corners and the middle of the box, as points of its
    /// footprint, for looking at the ground under it.
    pub(super) fn footprint(&self) -> [Vec3; 5] {
        let [x, y, z] = self.axes;
        let [hx, hy, hz] = self.half;
        let low = minus(self.centre, scaled(z, hz));
        let corner = |sx: f64, sy: f64| plus(low, plus(scaled(x, sx * hx), scaled(y, sy * hy)));
        [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
            low,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEVEL: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn cube(at: Vec3) -> Obb {
        Obb::of(at, &LEVEL, 1.0, [-50.0, -50.0, -50.0], [50.0, 50.0, 50.0])
    }

    #[test]
    fn boxes_that_stand_in_each_other_have_a_depth_and_apart_ones_none() {
        let a = cube([0.0, 0.0, 0.0]);
        assert!((a.depth(&cube([60.0, 0.0, 0.0])) - 40.0).abs() < 1e-9);
        assert!(a.depth(&cube([150.0, 0.0, 0.0])) <= 0.0);
        // Turned by 45 degrees the corner reaches further.
        let turned = cube([0.0, 0.0, 0.0]).moved(&turned(45.0), [0.0, 0.0, 0.0], [120.0, 0.0, 0.0]);
        assert!(a.depth(&turned) > 0.0);
        assert!(a.depth(&cube([0.0, 0.0, 150.0])) <= 0.0);
    }

    #[test]
    fn a_clockwise_turn_takes_north_to_east() {
        let carried = apply(&turned(90.0), [0.0, 1.0, 0.0]);
        assert!((carried[0] - 1.0).abs() < 1e-9 && carried[1].abs() < 1e-9);
    }

    #[test]
    fn the_footprint_lies_at_the_bottom() {
        let points = cube([10.0, 20.0, 30.0]).footprint();
        assert!(points.iter().all(|point| (point[2] - -20.0).abs() < 1e-9));
        assert_eq!(points[4], [10.0, 20.0, -20.0]);
    }
}
