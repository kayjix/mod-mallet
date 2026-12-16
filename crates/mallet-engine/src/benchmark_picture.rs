//! A picture of one benchmark run, for the developer: the game's paths in
//! red, the generated paths in blue, both in white, seen from above. Made
//! only where the environment names a folder (`MALLET_BENCHMARK_PICTURES`).

use std::path::Path;

use mallet_core::facts::navmeshes::{GroundCell, NavmeshShape};

/// Game units to a pixel.
const UNITS: f64 = 4.0;

/// The most pixels along a side.
const MOST: usize = 1_400;

/// Writes the picture of `reference` and `generated` over the box from
/// `min` to `max` to `path`, as a PNG. Nothing happens if it cannot be
/// written.
pub(crate) fn write(
    path: &Path,
    min: [f64; 2],
    max: [f64; 2],
    reference: &[NavmeshShape],
    generated: &[NavmeshShape],
    ground: &[GroundCell],
) {
    let wide = pixels((max[0] - min[0]) / UNITS);
    let high = pixels((max[1] - min[1]) / UNITS);
    let mut marks = vec![0u8; wide * high];
    paint(&mut marks, (wide, high), min, reference, 1);
    paint(&mut marks, (wide, high), min, generated, 2);
    // Where the generated paths lie high above the land: another colour.
    let mut high_up = vec![false; wide * high];
    for shape in generated {
        for triangle in &shape.triangles {
            let corners: Vec<[i32; 3]> = triangle
                .iter()
                .filter_map(|corner| shape.vertices.get(usize::try_from(*corner).ok()?).copied())
                .collect();
            let [a, b, c] = corners.as_slice() else {
                continue;
            };
            let middle = [
                (f64::from(a[0]) + f64::from(b[0]) + f64::from(c[0])) / 3.0,
                (f64::from(a[1]) + f64::from(b[1]) + f64::from(c[1])) / 3.0,
                (f64::from(a[2]) + f64::from(b[2]) + f64::from(c[2])) / 3.0,
            ];
            let Some(land) = land_at(ground, middle[0], middle[1]) else {
                continue;
            };
            if middle[2] - land > 120.0 {
                let column = clamp((middle[0] - min[0]) / UNITS, wide);
                let row = clamp((middle[1] - min[1]) / UNITS, high);
                for dy in 0..3usize {
                    for dx in 0..3usize {
                        if let Some(slot) = high_up.get_mut(
                            (row + dy).saturating_sub(1).min(high - 1) * wide
                                + (column + dx).saturating_sub(1).min(wide - 1),
                        ) {
                            *slot = true;
                        }
                    }
                }
            }
        }
    }
    let mut raw = Vec::with_capacity((wide * 3 + 1) * high);
    for row in (0..high).rev() {
        raw.push(0);
        for column in 0..wide {
            let mark = marks.get(row * wide + column).copied().unwrap_or(0);
            let up = high_up.get(row * wide + column).copied().unwrap_or(false);
            raw.extend(match mark {
                2 if up => [200, 60, 220],
                0 => [28, 28, 28],
                1 => [220, 40, 40],
                2 => [60, 90, 230],
                _ => [235, 235, 235],
            });
        }
    }
    let _ = std::fs::write(path, png(wide, high, &raw));
}

fn pixels(value: f64) -> usize {
    let whole = value.ceil().clamp(1.0, 1_400.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pixels = whole as usize;
    pixels.min(MOST)
}

/// Marks the pixels the triangles of `shapes` cover with `bit`.
fn paint(
    marks: &mut [u8],
    (wide, high): (usize, usize),
    min: [f64; 2],
    shapes: &[NavmeshShape],
    bit: u8,
) {
    for shape in shapes {
        for triangle in &shape.triangles {
            let corners: Vec<[f64; 2]> = triangle
                .iter()
                .filter_map(|corner| {
                    let vertex = shape.vertices.get(usize::try_from(*corner).ok()?)?;
                    Some([
                        (f64::from(vertex[0]) - min[0]) / UNITS,
                        (f64::from(vertex[1]) - min[1]) / UNITS,
                    ])
                })
                .collect();
            let [a, b, c] = corners.as_slice() else {
                continue;
            };
            let low = [a[0].min(b[0]).min(c[0]), a[1].min(b[1]).min(c[1])];
            let top = [a[0].max(b[0]).max(c[0]), a[1].max(b[1]).max(c[1])];
            let (first_column, last_column) =
                (clamp(low[0].floor(), wide), clamp(top[0].ceil(), wide));
            let (first_row, last_row) = (clamp(low[1].floor(), high), clamp(top[1].ceil(), high));
            for row in first_row..=last_row {
                for column in first_column..=last_column {
                    let at = [to_f64(column) + 0.5, to_f64(row) + 0.5];
                    if inside(*a, *b, *c, at)
                        && let Some(mark) = marks.get_mut(row * wide + column)
                    {
                        *mark |= bit;
                    }
                }
            }
        }
    }
}

fn clamp(value: f64, size: usize) -> usize {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = value.clamp(0.0, 1.0e6) as usize;
    at.min(size.saturating_sub(1))
}

#[allow(clippy::cast_precision_loss)]
fn to_f64(value: usize) -> f64 {
    value as f64
}

fn inside(a: [f64; 2], b: [f64; 2], c: [f64; 2], p: [f64; 2]) -> bool {
    let side =
        |u: [f64; 2], v: [f64; 2]| (v[0] - u[0]) * (p[1] - u[1]) - (v[1] - u[1]) * (p[0] - u[0]);
    let (x, y, z) = (side(a, b), side(b, c), side(c, a));
    (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
}

/// A PNG of `raw` rows (each starting with its filter byte), stored
/// without compression.
fn png(wide: usize, high: usize, raw: &[u8]) -> Vec<u8> {
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut header = Vec::new();
    header.extend(u32::try_from(wide).unwrap_or(0).to_be_bytes());
    header.extend(u32::try_from(high).unwrap_or(0).to_be_bytes());
    header.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, *b"IHDR", &header);
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (index, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(index + 1 == blocks.len()));
        let length = u16::try_from(block.len()).unwrap_or(0);
        zlib.extend(length.to_le_bytes());
        zlib.extend((!length).to_le_bytes());
        zlib.extend(*block);
    }
    zlib.extend(adler(raw).to_be_bytes());
    chunk(&mut out, *b"IDAT", &zlib);
    chunk(&mut out, *b"IEND", &[]);
    out
}

fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend(u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc(&body).to_be_bytes());
}

fn adler(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn crc(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// The height of the land at a point, from the first cell that has it.
fn land_at(ground: &[GroundCell], x: f64, y: f64) -> Option<f64> {
    for cell in ground {
        if cell.heights.len() != 33 * 33 {
            continue;
        }
        let (west, south) = (f64::from(cell.x) * 4096.0, f64::from(cell.y) * 4096.0);
        if x < west || x >= west + 4096.0 || y < south || y >= south + 4096.0 {
            continue;
        }
        let column = (((x - west) / 128.0).floor().clamp(0.0, 31.0)) as usize;
        let row = (((y - south) / 128.0).floor().clamp(0.0, 31.0)) as usize;
        return cell
            .heights
            .get(row * 33 + column)
            .map(|height| f64::from(*height));
    }
    None
}

/// Prints how steep the triangles are: those of the game's paths, and those
/// of the generated paths that the game's do not cover, in steps of five
/// degrees, weighted by area.
pub(crate) fn slopes(name: &str, reference: &[NavmeshShape], generated: &[NavmeshShape]) {
    let histogram = |shapes: &[NavmeshShape], only_new: Option<&[NavmeshShape]>| {
        let mut bins = [0.0f64; 19];
        for shape in shapes {
            for triangle in &shape.triangles {
                let corners: Vec<[f64; 3]> = triangle
                    .iter()
                    .filter_map(|corner| {
                        Some(
                            shape
                                .vertices
                                .get(usize::try_from(*corner).ok()?)?
                                .map(f64::from),
                        )
                    })
                    .collect();
                let [a, b, c] = corners.as_slice() else {
                    continue;
                };
                let middle = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
                if let Some(others) = only_new
                    && covered(others, middle)
                {
                    continue;
                }
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let n = [
                    u[1] * v[2] - u[2] * v[1],
                    u[2] * v[0] - u[0] * v[2],
                    u[0] * v[1] - u[1] * v[0],
                ];
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if length < 1e-9 {
                    continue;
                }
                let degrees = (n[2].abs() / length).clamp(0.0, 1.0).acos().to_degrees();
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let bin = ((degrees / 5.0) as usize).min(18);
                if let Some(slot) = bins.get_mut(bin) {
                    *slot += length / 2.0;
                }
            }
        }
        bins
    };
    let show = |bins: [f64; 19]| {
        let total: f64 = bins.iter().sum::<f64>().max(1.0);
        bins.iter()
            .map(|bin| format!("{:.0}", 100.0 * bin / total))
            .collect::<Vec<_>>()
            .join(" ")
    };
    println!("slopes of {name} (percent of area, 0-5, 5-10, ... degrees)");
    println!("  game's paths:      {}", show(histogram(reference, None)));
    println!("  generated paths:   {}", show(histogram(generated, None)));
    println!(
        "  generated, not in the game's: {}",
        show(histogram(generated, Some(reference)))
    );
}

/// Whether a triangle of `shapes` lies over `at`, seen from above.
fn covered(shapes: &[NavmeshShape], at: [f64; 2]) -> bool {
    shapes.iter().any(|shape| {
        shape.triangles.iter().any(|triangle| {
            let corners: Vec<[f64; 2]> = triangle
                .iter()
                .filter_map(|corner| {
                    let vertex = shape.vertices.get(usize::try_from(*corner).ok()?)?;
                    Some([f64::from(vertex[0]), f64::from(vertex[1])])
                })
                .collect();
            let [a, b, c] = corners.as_slice() else {
                return false;
            };
            inside(*a, *b, *c, at)
        })
    })
}

/// Writes two pictures side by side, the game's paths and the generated
/// ones, each coloured by height.
pub(crate) fn heights(
    path: &Path,
    min: [f64; 2],
    max: [f64; 2],
    reference: &[NavmeshShape],
    generated: &[NavmeshShape],
) {
    let wide = pixels((max[0] - min[0]) / UNITS);
    let high = pixels((max[1] - min[1]) / UNITS);
    let (mut low_z, mut top_z) = (f64::MAX, f64::MIN);
    for shape in reference.iter().chain(generated) {
        for vertex in &shape.vertices {
            low_z = low_z.min(f64::from(vertex[2]));
            top_z = top_z.max(f64::from(vertex[2]));
        }
    }
    let span = (top_z - low_z).max(1.0);
    let mut image = vec![[28u8, 28, 28]; wide * 2 * high];
    for (side, shapes) in [reference, generated].into_iter().enumerate() {
        for shape in shapes {
            for triangle in &shape.triangles {
                let corners: Vec<[f64; 3]> = triangle
                    .iter()
                    .filter_map(|corner| {
                        let vertex = shape.vertices.get(usize::try_from(*corner).ok()?)?;
                        Some([
                            (f64::from(vertex[0]) - min[0]) / UNITS,
                            (f64::from(vertex[1]) - min[1]) / UNITS,
                            f64::from(vertex[2]),
                        ])
                    })
                    .collect();
                let [a, b, c] = corners.as_slice() else {
                    continue;
                };
                let (first_column, last_column) = (
                    clamp(a[0].min(b[0]).min(c[0]).floor(), wide),
                    clamp(a[0].max(b[0]).max(c[0]).ceil(), wide),
                );
                let (first_row, last_row) = (
                    clamp(a[1].min(b[1]).min(c[1]).floor(), high),
                    clamp(a[1].max(b[1]).max(c[1]).ceil(), high),
                );
                let z = (a[2] + b[2] + c[2]) / 3.0;
                let share = ((z - low_z) / span).clamp(0.0, 1.0);
                let colour = [
                    (255.0 * share) as u8,
                    (255.0 * (1.0 - (2.0 * share - 1.0).abs())) as u8,
                    (255.0 * (1.0 - share)) as u8,
                ];
                for row in first_row..=last_row {
                    for column in first_column..=last_column {
                        let at = [to_f64(column) + 0.5, to_f64(row) + 0.5];
                        if inside([a[0], a[1]], [b[0], b[1]], [c[0], c[1]], at)
                            && let Some(slot) = image.get_mut(row * wide * 2 + side * wide + column)
                        {
                            *slot = colour;
                        }
                    }
                }
            }
        }
    }
    let mut raw = Vec::with_capacity((wide * 2 * 3 + 1) * high);
    for row in (0..high).rev() {
        raw.push(0);
        for column in 0..wide * 2 {
            raw.extend(
                image
                    .get(row * wide * 2 + column)
                    .copied()
                    .unwrap_or([0; 3]),
            );
        }
    }
    let _ = std::fs::write(path, png(wide * 2, high, &raw));
}

/// Prints the share of the area of each set of meshes by height, in steps
/// of 64 units.
pub(crate) fn levels(reference: &[NavmeshShape], generated: &[NavmeshShape]) {
    let histogram = |shapes: &[NavmeshShape]| {
        let mut bins: std::collections::BTreeMap<i64, f64> = std::collections::BTreeMap::new();
        for shape in shapes {
            for triangle in &shape.triangles {
                let corners: Vec<[f64; 3]> = triangle
                    .iter()
                    .filter_map(|corner| {
                        Some(
                            shape
                                .vertices
                                .get(usize::try_from(*corner).ok()?)?
                                .map(f64::from),
                        )
                    })
                    .collect();
                let [a, b, c] = corners.as_slice() else {
                    continue;
                };
                let area =
                    ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
                let z = (a[2] + b[2] + c[2]) / 3.0;
                #[allow(clippy::cast_possible_truncation)]
                let bin = (z / 64.0).floor() as i64;
                *bins.entry(bin).or_default() += area;
            }
        }
        bins
    };
    let (reference, generated) = (histogram(reference), histogram(generated));
    let keys: std::collections::BTreeSet<i64> =
        reference.keys().chain(generated.keys()).copied().collect();
    println!("levels (square metres of 64-unit bins of height): bin game generated");
    for key in keys {
        let metres = |value: Option<&f64>| value.copied().unwrap_or(0.0) / (70.0 * 70.0);
        println!(
            "  {:>6}: {:>8.1} {:>8.1}",
            key * 64,
            metres(reference.get(&key)),
            metres(generated.get(&key))
        );
    }
}

/// Prints how far the generated paths lie above or below the game's where
/// both cover a spot: the share of generated triangles (by area) in steps.
pub(crate) fn offsets(reference: &[NavmeshShape], generated: &[NavmeshShape]) {
    let corners_of = |shape: &NavmeshShape, triangle: &[u32; 3]| -> Option<[[f64; 3]; 3]> {
        let at = |index: u32| {
            Some(
                shape
                    .vertices
                    .get(usize::try_from(index).ok()?)?
                    .map(f64::from),
            )
        };
        Some([at(triangle[0])?, at(triangle[1])?, at(triangle[2])?])
    };
    // The game's triangles in buckets of 128 units.
    let mut buckets: std::collections::HashMap<(i64, i64), Vec<[[f64; 3]; 3]>> =
        std::collections::HashMap::new();
    for shape in reference {
        for triangle in &shape.triangles {
            let Some(corners) = corners_of(shape, triangle) else {
                continue;
            };
            let low = corners
                .iter()
                .fold([f64::MAX; 2], |m, c| [m[0].min(c[0]), m[1].min(c[1])]);
            let high = corners
                .iter()
                .fold([f64::MIN; 2], |m, c| [m[0].max(c[0]), m[1].max(c[1])]);
            #[allow(clippy::cast_possible_truncation)]
            for x in (low[0] / 128.0).floor() as i64..=(high[0] / 128.0).floor() as i64 {
                #[allow(clippy::cast_possible_truncation)]
                for y in (low[1] / 128.0).floor() as i64..=(high[1] / 128.0).floor() as i64 {
                    buckets.entry((x, y)).or_default().push(corners);
                }
            }
        }
    }
    let mut counts = [0.0f64; 8];
    let edges = [5.0, 10.0, 20.0, 40.0, 80.0, 160.0, f64::MAX];
    let mut uncovered = 0.0;
    for shape in generated {
        for triangle in &shape.triangles {
            let Some([a, b, c]) = corners_of(shape, triangle) else {
                continue;
            };
            let area = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
            let m = [
                (a[0] + b[0] + c[0]) / 3.0,
                (a[1] + b[1] + c[1]) / 3.0,
                (a[2] + b[2] + c[2]) / 3.0,
            ];
            #[allow(clippy::cast_possible_truncation)]
            let key = ((m[0] / 128.0).floor() as i64, (m[1] / 128.0).floor() as i64);
            let mut best: Option<f64> = None;
            for [p, q, r] in buckets.get(&key).into_iter().flatten() {
                let s = |u: &[f64; 3], v: &[f64; 3]| {
                    (v[0] - u[0]) * (m[1] - u[1]) - (v[1] - u[1]) * (m[0] - u[0])
                };
                let (x, y, z) = (s(p, q), s(q, r), s(r, p));
                if (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0) {
                    let total = x + y + z;
                    if total.abs() < 1e-9 {
                        continue;
                    }
                    let height = (y * p[2] + z * q[2] + x * r[2]) / total;
                    let off = (height - m[2]).abs();
                    if best.is_none_or(|known| off < known) {
                        best = Some(off);
                    }
                }
            }
            match best {
                None => uncovered += area,
                Some(off) => {
                    let bin = edges.iter().position(|edge| off <= *edge).unwrap_or(6);
                    if let Some(slot) = counts.get_mut(bin) {
                        *slot += area;
                    }
                }
            }
        }
    }
    let total: f64 = counts.iter().sum::<f64>() + uncovered;
    let share = |value: f64| format!("{:.0}", 100.0 * value / total.max(1.0));
    println!(
        "generated paths by distance in height to the game's (percent of area): not covered {}, <=5 {}, <=10 {}, <=20 {}, <=40 {}, <=80 {}, <=160 {}, more {}",
        share(uncovered),
        share(counts[0]),
        share(counts[1]),
        share(counts[2]),
        share(counts[3]),
        share(counts[4]),
        share(counts[5]),
        share(counts[6])
    );
}
