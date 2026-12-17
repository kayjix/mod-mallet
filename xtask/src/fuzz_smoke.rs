//! A quick, deterministic stand-in for fuzzing that runs on stable Rust.
//!
//! The real fuzz targets (`fuzz/`, ADR 0013) need a nightly compiler and
//! run for minutes. This feeds the same functions (`fuzz/src/readers.rs`,
//! included here as it is) a few thousand inputs each: the synthetic files
//! the tests are built from, damaged in many ways, and random bytes. The
//! inputs come from fixed seeds, so a failure repeats. A reader that panics
//! or takes seconds on one input fails the run, and the input is kept.

use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use mallet_formats_bethesda::fixture::{
    self, Ba2Options, Ba2Texture, BsaOptions, RecordSpec, collision,
};
use mallet_formats_bethesda::navmesh_write::{DoorTriangle, EdgeLink, Grid, NavmeshData, Triangle};

// Also compiled by the fuzz crate, where the functions are public.
#[allow(unreachable_pub)]
#[path = "../../fuzz/src/readers.rs"]
mod readers;

/// An input that keeps one reader busy longer than this is a failure: the
/// readers are bounded by the size of their input.
const SLOW: Duration = Duration::from_secs(2);

/// An input that has kept one reader busy this long is a hang: the run is
/// ended, since a reader in a loop never returns to be measured.
const HANG: Duration = Duration::from_secs(20);

/// What the watchdog looks at: the reader and input in work, and since when.
type InWork = Arc<Mutex<Option<(Instant, String, Vec<u8>)>>>;

/// Ends the run, keeping the input, if one reader does not return in `HANG`.
fn watchdog(kept: PathBuf, work: InWork) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let stuck = work.lock().ok().and_then(|slot| {
                slot.as_ref()
                    .filter(|(since, _, _)| since.elapsed() > HANG)
                    .map(|(_, name, input)| (name.clone(), input.clone()))
            });
            if let Some((name, input)) = stuck {
                let file = save(&kept, &name, u32::MAX, &input);
                eprintln!(
                    "error: the {name} reader did not return within {} s; input kept as {}",
                    HANG.as_secs(),
                    file.display()
                );
                std::process::exit(1);
            }
        }
    });
}

/// One kind of file: the function that reads it and the files to start from.
struct Target {
    name: &'static str,
    read: fn(&[u8]),
    seeds: Vec<Vec<u8>>,
}

/// Runs every reader on `inputs` inputs each. With `write_seeds`, only
/// writes the starting files as a corpus for `cargo fuzz` and stops.
pub(crate) fn run(root: &Path, inputs: u32, seed: u64, write_seeds: Option<&Path>) -> Result<()> {
    let targets = targets();
    if let Some(folder) = write_seeds {
        for target in &targets {
            let dir = folder.join(target.name);
            std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
            for (number, bytes) in target.seeds.iter().enumerate() {
                std::fs::write(dir.join(format!("seed-{number}.bin")), bytes)
                    .with_context(|| format!("writing a seed into {}", dir.display()))?;
            }
        }
        println!("seeds written into {}", folder.display());
        return Ok(());
    }

    let kept = root.join("target").join("fuzz-smoke");
    let failure: &Mutex<String> = Box::leak(Box::new(Mutex::new(String::new())));
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if let Ok(mut text) = failure.lock() {
            *text = info.to_string();
        }
    }));

    let work: InWork = Arc::new(Mutex::new(None));
    watchdog(kept.clone(), Arc::clone(&work));
    let started = Instant::now();
    let mut problems = Vec::new();
    for (index, target) in targets.iter().enumerate() {
        let reader_started = Instant::now();
        let mut random = Random::new(seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9));
        let mut failed = 0_u32;
        for number in 0..inputs {
            let input = make_input(&mut random, &target.seeds, number);
            let begun = Instant::now();
            if let Ok(mut slot) = work.lock() {
                *slot = Some((begun, target.name.to_string(), input.clone()));
            }
            let outcome = panic::catch_unwind(AssertUnwindSafe(|| (target.read)(&input)));
            if let Ok(mut slot) = work.lock() {
                *slot = None;
            }
            let slow = begun.elapsed() > SLOW;
            if outcome.is_err() || slow {
                failed += 1;
                let what = if slow {
                    format!("took {} ms", begun.elapsed().as_millis())
                } else {
                    failure
                        .lock()
                        .map_or_else(|_| String::new(), |text| text.clone())
                };
                let file = save(&kept, target.name, number, &input);
                problems.push(format!(
                    "{} (input {number}): {what}\n    kept as {}",
                    target.name,
                    file.display()
                ));
                if failed >= 3 {
                    break;
                }
            }
        }
        println!(
            "{:<12} {:>6} inputs {:>6} ms",
            target.name,
            inputs,
            reader_started.elapsed().as_millis()
        );
    }
    panic::set_hook(previous);
    println!("fuzz smoke test: {} ms", started.elapsed().as_millis());
    if problems.is_empty() {
        Ok(())
    } else {
        bail!(
            "the readers failed on damaged input:\n  {}",
            problems.join("\n  ")
        );
    }
}

/// Keeps the input that made a reader fail; where, is returned.
fn save(folder: &Path, name: &str, number: u32, input: &[u8]) -> PathBuf {
    let file = folder.join(format!("{name}-{number}.bin"));
    if std::fs::create_dir_all(folder).is_ok() {
        let _ = std::fs::write(&file, input);
    }
    file
}

/// The next input: a damaged seed, or, now and then, bytes of no format.
fn make_input(random: &mut Random, seeds: &[Vec<u8>], number: u32) -> Vec<u8> {
    // The seeds themselves come first, unharmed.
    if let Some(seed) = usize::try_from(number).ok().and_then(|n| seeds.get(n)) {
        return seed.clone();
    }
    if random.below(10) == 0 || seeds.is_empty() {
        let limit = if random.below(4) == 0 { 4096 } else { 64 };
        let len = random.below(limit);
        return (0..len).map(|_| random.byte()).collect();
    }
    let mut bytes = seeds
        .get(random.below(seeds.len()))
        .cloned()
        .unwrap_or_default();
    for _ in 0..=random.below(4) {
        damage(random, &mut bytes, seeds);
    }
    bytes
}

/// Values that sizes and counts go wrong with.
const AWKWARD: [u32; 9] = [
    0,
    1,
    2,
    0x7F,
    0xFF,
    0xFFFF,
    0x7FFF_FFFF,
    0x8000_0000,
    0xFFFF_FFFF,
];

/// Damages `bytes` in one way.
fn damage(random: &mut Random, bytes: &mut Vec<u8>, seeds: &[Vec<u8>]) {
    let at = random.below(bytes.len().max(1));
    match random.below(8) {
        0 => {
            if let Some(byte) = bytes.get_mut(at) {
                *byte ^= 1 << random.below(8);
            }
        }
        1 => {
            if let Some(byte) = bytes.get_mut(at) {
                *byte = random.byte();
            }
        }
        2 | 3 => {
            // An awkward number over a count or size.
            let value = AWKWARD
                .get(random.below(AWKWARD.len()))
                .copied()
                .unwrap_or(0);
            let width = if random.below(2) == 0 { 4 } else { 2 };
            for (offset, byte) in value.to_le_bytes().iter().take(width).enumerate() {
                if let Some(slot) = bytes.get_mut(at.saturating_add(offset)) {
                    *slot = *byte;
                }
            }
        }
        4 => bytes.truncate(at),
        5 => {
            let end = at.saturating_add(random.below(16)).min(bytes.len());
            bytes.drain(at..end);
        }
        6 => {
            let extra: Vec<u8> = (0..=random.below(16)).map(|_| random.byte()).collect();
            let at = at.min(bytes.len());
            bytes.splice(at..at, extra);
        }
        _ => {
            // A piece of another seed in the middle of this one.
            let other = seeds.get(random.below(seeds.len())).cloned();
            if let Some(other) = other {
                let from = random.below(other.len().max(1));
                let to = from.saturating_add(random.below(64)).min(other.len());
                let piece = other.get(from..to).unwrap_or_default().to_vec();
                let at = at.min(bytes.len());
                bytes.splice(at..at, piece);
            }
        }
    }
}

/// A small, fixed-seed source of numbers (splitmix64).
struct Random(u64);

impl Random {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to, not including, `limit` (0 if that is 0).
    fn below(&mut self, limit: usize) -> usize {
        let limit = u64::try_from(limit).unwrap_or(u64::MAX);
        usize::try_from(self.next().checked_rem(limit).unwrap_or(0)).unwrap_or(0)
    }

    fn byte(&mut self) -> u8 {
        u8::try_from(self.next() & 0xFF).unwrap_or(0)
    }
}

/// Every reader with the files it starts from.
fn targets() -> Vec<Target> {
    vec![
        Target {
            name: "plugin",
            read: readers::plugin,
            seeds: plugin_seeds(),
        },
        Target {
            name: "bsa",
            read: readers::bsa,
            seeds: bsa_seeds(),
        },
        Target {
            name: "ba2",
            read: readers::ba2,
            seeds: ba2_seeds(),
        },
        Target {
            name: "nif",
            read: readers::nif,
            seeds: nif_seeds(),
        },
        Target {
            name: "navmesh",
            read: readers::navmesh,
            seeds: navmesh_seeds(),
        },
        Target {
            name: "steam_stats",
            read: readers::steam_stats,
            seeds: steam_seeds(),
        },
        Target {
            name: "fomod",
            read: readers::fomod,
            seeds: fomod_seeds(),
        },
        Target {
            name: "dds",
            read: readers::dds,
            seeds: dds_seeds(),
        },
        Target {
            name: "small_files",
            read: readers::small_files,
            seeds: small_seeds(),
        },
    ]
}

fn plugin_seeds() -> Vec<Vec<u8>> {
    let navmesh = RecordSpec::new(*b"NAVM", 0x0100_0001).with(*b"NVNM", navmesh_data());
    let npc = RecordSpec::new(*b"NPC_", 0x0000_0800)
        .with(*b"EDID", fixture::zstring("Guard"))
        .with(*b"FULL", fixture::zstring("A guard"));
    let compressed = RecordSpec::new(*b"WEAP", 0x0000_0801)
        .with(*b"EDID", fixture::zstring("Sword"))
        .compressed();
    let cell = RecordSpec::new(*b"CELL", 0x0000_0900).with(*b"EDID", fixture::zstring("Room"));
    let door = RecordSpec::new(*b"REFR", 0x0000_0901).with(*b"NAME", vec![1, 2, 3, 4]);
    let placed_navmesh = RecordSpec::new(*b"NAVM", 0x0000_0902).with(*b"NVNM", navmesh_data());
    vec![
        fixture::plugin(
            &["Skyrim.esm", "Update.esm"],
            0x81,
            &[
                (*b"NPC_", vec![npc.clone()]),
                (*b"WEAP", vec![compressed]),
                (*b"NAVM", vec![navmesh]),
            ],
        ),
        fixture::plugin(&[], 0, &[]),
        fixture::plugin_with_raw_groups(
            &["Skyrim.esm"],
            0x200,
            &[fixture::interior_cells(&[(
                cell,
                vec![door, placed_navmesh],
            )])],
        ),
    ]
}

fn bsa_seeds() -> Vec<Vec<u8>> {
    let files: [(&str, &[u8]); 2] = [
        (
            "meshes\\armor\\iron.nif",
            b"mesh bytes mesh bytes mesh bytes",
        ),
        ("textures\\iron.dds", b"texture bytes"),
    ];
    let options = |version, compressed, embedded_names| BsaOptions {
        version,
        compressed,
        embedded_names,
    };
    vec![
        fixture::bsa_with(&files, options(105, false, false)),
        fixture::bsa_with(&files, options(105, true, false)),
        fixture::bsa_with(&files, options(104, false, false)),
        fixture::bsa_with(&files, options(105, true, true)),
        fixture::bsa(&["a\\b.nif", "a\\c.nif", "d\\e.txt"]),
    ]
}

fn ba2_seeds() -> Vec<Vec<u8>> {
    let files: [(&str, &[u8]); 2] = [
        ("meshes\\a.nif", b"mesh bytes mesh bytes mesh bytes"),
        ("scripts\\b.pex", b"script"),
    ];
    let options = |version, compressed| Ba2Options {
        version,
        compressed,
    };
    let texture = |chunks: Vec<Vec<u8>>| Ba2Texture {
        path: "textures\\t.dds",
        width: 8,
        height: 8,
        mip_count: 2,
        format: 71,
        cubemap: false,
        chunks,
    };
    vec![
        fixture::ba2_with(&files, options(1, false)),
        fixture::ba2_with(&files, options(1, true)),
        fixture::ba2_with(&files, options(3, true)),
        fixture::ba2_with(&files, options(7, false)),
        fixture::ba2_textures(&[texture(vec![vec![7; 32], vec![9; 8]])], options(1, true)),
        fixture::ba2(&["a\\b.nif"]),
    ]
}

fn nif_seeds() -> Vec<Vec<u8>> {
    vec![
        fixture::nif(&[
            &["textures\\a.dds", "textures\\a_n.dds"],
            &["textures\\b.dds"],
        ]),
        fixture::nif_with_padding(&[&["textures\\a.dds"]], 7),
        collision::box_mesh([1.0, 2.0, 3.0], [10.0, 0.0, 0.0], 1),
        collision::nif(&[("NiNode", collision::node([0.0; 3], -1, &[]))]),
    ]
}

fn navmesh_data() -> Vec<u8> {
    let triangle = |vertices, edges, flags| Triangle {
        vertices,
        edges,
        flags,
        cover: 0,
    };
    NavmeshData {
        version: 12,
        checksum: 0xABCD,
        worldspace: 0x3C,
        parent: 0,
        vertices: vec![
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            [0.0, 100.0, 0.0],
            [100.0, 100.0, 5.0],
        ],
        triangles: vec![
            triangle([0, 1, 2], [1, 0xFFFF, 0xFFFF], 0),
            triangle([1, 3, 2], [0xFFFF, 0xFFFF, 0], 1),
        ],
        edge_links: vec![EdgeLink {
            kind: 1,
            navmesh: 0x0100_0002,
            triangle: 4,
        }],
        doors: vec![DoorTriangle {
            triangle: 1,
            kind: 0,
            door: 0x0100_0005,
        }],
        cover_triangles: vec![0],
        grid: Grid {
            size: 2,
            square: [50.0, 50.0],
            min: [0.0, 0.0, 0.0],
            max: [100.0, 100.0, 5.0],
            cells: vec![vec![0], vec![0, 1], vec![], vec![1]],
        },
        rest: vec![0, 0, 0, 0],
    }
    .write()
    .unwrap_or_default()
}

fn navmesh_seeds() -> Vec<Vec<u8>> {
    let mut fallout = navmesh_data();
    if let Some(version) = fallout.get_mut(..4) {
        version.copy_from_slice(&15_u32.to_le_bytes());
    }
    // The pieces of a record of Fallout 3's layout, as the reader cuts them.
    let split = vec![(2 << 3) | 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    vec![navmesh_data(), fallout, split]
}

/// Binary key-values: a section holding text, numbers and a nested section.
fn steam_seeds() -> Vec<Vec<u8>> {
    let mut stats = vec![0];
    stats.extend(b"cache\0");
    stats.push(2);
    stats.extend(b"crc\0");
    stats.extend(7_u32.to_le_bytes());
    stats.push(0);
    stats.extend(b"stats\0");
    stats.push(0);
    stats.extend(b"1\0");
    stats.push(2);
    stats.extend(b"data\0");
    stats.extend(0x0000_0005_u32.to_le_bytes());
    stats.extend([8, 8, 8, 8]);
    let mut schema = vec![0];
    schema.extend(b"1234\0");
    schema.push(1);
    schema.extend(b"gamename\0Game\0");
    schema.extend([8, 8]);
    vec![stats, schema]
}

fn fomod_seeds() -> Vec<Vec<u8>> {
    let xml = r#"<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <moduleName>Example</moduleName>
  <installSteps order="Explicit">
    <installStep name="Choose">
      <optionalFileGroups order="Explicit">
        <group name="Body" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="Light">
              <description>Light</description>
              <image path="fomod/light.png"/>
              <files><file source="light/a.esp" destination="a.esp" priority="1"/></files>
              <typeDescriptor><type name="Recommended"/></typeDescriptor>
            </plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
  </installSteps>
  <conditionalFileInstalls><patterns><pattern>
    <dependencies operator="And"><fileDependency file="x.esp" state="Active"/></dependencies>
    <files><folder source="x" destination=""/></files>
  </pattern></patterns></conditionalFileInstalls>
</config>"#;
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(xml.encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    vec![xml.as_bytes().to_vec(), utf16]
}

/// A texture of 4 by 4 pixels in BC1, and one of 8 by 8 in a plain format.
fn dds_seeds() -> Vec<Vec<u8>> {
    let header = |width: u32, height: u32, levels: u32, pixel_format: [u32; 8]| {
        let mut words = [0_u32; 31];
        let mut set = |at: usize, value: u32| {
            if let Some(word) = words.get_mut(at) {
                *word = value;
            }
        };
        set(0, 124);
        set(1, 0x0002_100F);
        set(2, height);
        set(3, width);
        set(6, levels);
        for (number, value) in pixel_format.iter().enumerate() {
            set(18 + number, *value);
        }
        let mut bytes = b"DDS ".to_vec();
        bytes.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        bytes
    };
    let fourcc = |code: &[u8; 4]| [32, 4, u32::from_le_bytes(*code), 0, 0, 0, 0, 0];
    let mut bc1 = header(4, 4, 1, fourcc(b"DXT1"));
    bc1.extend([0xFF; 8]);
    let mut bc3 = header(8, 8, 2, fourcc(b"DXT5"));
    bc3.extend([0x55; 64 + 16]);
    let mut rgba = header(
        4,
        4,
        1,
        [32, 0x41, 0, 32, 0xFF, 0xFF00, 0xFF_0000, 0xFF00_0000],
    );
    rgba.extend([0x80; 64]);
    vec![bc1, bc3, rgba]
}

/// A table of strings, a compiled script's start and a material's start.
fn small_seeds() -> Vec<Vec<u8>> {
    let mut strings = Vec::new();
    strings.extend(2_u32.to_le_bytes());
    strings.extend(12_u32.to_le_bytes());
    strings.extend(1_u32.to_le_bytes());
    strings.extend(0_u32.to_le_bytes());
    strings.extend(2_u32.to_le_bytes());
    strings.extend(6_u32.to_le_bytes());
    strings.extend(b"Hello\0World\0");
    // Big-endian, as Skyrim's: version, game, compile time, three texts,
    // two strings, and debug information with one function.
    let text = |bytes: &mut Vec<u8>, text: &[u8]| {
        bytes.extend(u16::try_from(text.len()).unwrap_or(0).to_be_bytes());
        bytes.extend(text);
    };
    let mut pex = vec![0xFA, 0x57, 0xC0, 0xDE, 3, 2, 0, 1];
    pex.extend(1_700_000_000_u64.to_be_bytes());
    text(&mut pex, b"a.psc");
    text(&mut pex, b"user");
    text(&mut pex, b"machine");
    pex.extend(2_u16.to_be_bytes());
    text(&mut pex, b"state");
    text(&mut pex, b"function");
    pex.push(1);
    pex.extend(1_700_000_000_u64.to_be_bytes());
    pex.extend(1_u16.to_be_bytes());
    for value in [0_u16, 0, 1] {
        pex.extend(value.to_be_bytes());
    }
    pex.push(0);
    pex.extend(2_u16.to_be_bytes());
    pex.extend(5_u16.to_be_bytes());
    pex.extend(6_u16.to_be_bytes());
    pex.extend([0; 16]);
    let mut material = b"BGSM".to_vec();
    material.extend(2_u32.to_le_bytes());
    material.extend([0; 60]);
    material.extend(11_u32.to_le_bytes());
    material.extend(b"a\\color.dds\0");
    vec![strings, pex, material]
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use mallet_formats_bethesda::plugin::{self, Request};
    use mallet_formats_bethesda::{ba2, bsa, dds, material, navmesh, nif, pex, strings};

    use super::*;

    /// Every seed is a file the reader accepts: damaging an input only
    /// tests something if the undamaged one gets past the first checks.
    #[test]
    fn the_seeds_are_files_the_readers_accept() {
        for seed in plugin_seeds() {
            let request = Request {
                flat: &[*b"NPC_", *b"NAVM"],
                ..Request::default()
            };
            assert!(plugin::read_request(&mut Cursor::new(&seed), &request).is_ok());
        }
        for seed in bsa_seeds() {
            assert!(bsa::parse_directory(&seed).is_ok());
        }
        for seed in ba2_seeds() {
            assert!(ba2::parse_directory(&seed).is_ok());
        }
        for seed in nif_seeds().iter().take(2) {
            assert!(nif::texture_paths(seed).is_ok());
        }
        for seed in navmesh_seeds().iter().take(1) {
            assert!(navmesh::geometry(seed).is_some());
        }
        for seed in steam_seeds() {
            assert_ne!(mallet_game_bethesda::steam_stats::parse(&seed).len(), 0);
        }
        for seed in fomod_seeds() {
            let text = mallet_format_fomod::decode(&seed);
            let installer = mallet_format_fomod::parse_installer(&text);
            assert!(installer.is_ok_and(|installer| !installer.steps.is_empty()));
        }
        for seed in dds_seeds() {
            assert!(dds::decode_level(&seed, 0).is_ok());
        }
        let small = small_seeds();
        assert!(
            small
                .first()
                .is_some_and(|seed| !strings::parse_strings(seed).is_empty())
        );
        assert!(
            small
                .get(1)
                .is_some_and(|seed| pex::read_script(seed).is_ok())
        );
        assert!(
            small
                .get(2)
                .is_some_and(|seed| material::main_texture(seed).is_ok())
        );
    }

    /// The same seed gives the same inputs, so that a failure repeats.
    #[test]
    fn the_inputs_repeat_with_the_seed() {
        let seeds = bsa_seeds();
        let inputs = |seed| {
            let mut random = Random::new(seed);
            (0..50)
                .map(|number| make_input(&mut random, &seeds, number))
                .collect::<Vec<_>>()
        };
        assert_eq!(inputs(7), inputs(7));
        assert_ne!(inputs(7), inputs(8));
    }
}
