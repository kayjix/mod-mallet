//! Where the time goes when a place of the Paths view opens with its 3D view
//! and the repair laid anew: the engine calls the window makes for the
//! Solitude harbour (Tamriel -16,22), each timed, with the size of what goes
//! over the wire as JSON. Reads the real setup only; nothing is written
//! except, where `MALLET_DUMP` names a file, the meshes of the cold round.
//! Run with
//! `cargo test -p mallet-engine --release --test load_probe -- --ignored --nocapture`.

#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::too_many_lines,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap
)]

use std::time::Instant;

use mallet_core::path_build::{PathBuild, PathRelay};
use mallet_core::paths_between::PathLocation;

fn options() -> mallet_engine::ScanOptions {
    let path = std::env::var_os("MALLET_SETTINGS")
        .map(std::path::PathBuf::from)
        .or_else(mallet_engine::default_settings_path)
        .unwrap();
    mallet_engine::load_settings(&path).unwrap().scan_options()
}

fn timed<T: serde::Serialize>(label: &str, run: impl FnOnce() -> T) -> T {
    let at = Instant::now();
    let found = run();
    let took = at.elapsed();
    let json = Instant::now();
    let text = serde_json::to_vec(&found).unwrap();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&text, &mut hasher);
    println!(
        "{label:<34} {:>6} ms   json {:>9} bytes ({} ms to serialise) hash {:016x}",
        took.as_millis(),
        text.len(),
        json.elapsed().as_millis(),
        std::hash::Hasher::finish(&hasher)
    );
    found
}

fn harbour(shift: i32) -> PathBuild {
    PathBuild {
        location: PathLocation::Exterior {
            world: "Tamriel".to_owned(),
            x: -16,
            y: 22,
        },
        plugin: String::new(),
        objects: Vec::new(),
        relay: Some(PathRelay {
            hidden: Vec::new(),
            moves: Vec::new(),
            within: Some([-65_000 - shift, 91_000, -62_000, 93_500]),
        }),
    }
}

#[test]
#[ignore = "reads the real setup"]
fn opening_the_harbour() {
    let options = options();
    let centre = [-16.0_f32 * 4096.0 + 2048.0, 22.0_f32 * 4096.0 + 2048.0];
    let radius = 8192.0;
    for (number, round) in ["cold", "warm", "warm again"].into_iter().enumerate() {
        println!("\n== {round}");
        let whole = Instant::now();
        let objects = timed("area_objects", || {
            mallet_engine::area_objects(&options, "Tamriel", centre, radius)
        })
        .unwrap();
        let _ = timed("area_land", || {
            mallet_engine::area_land(&options, "Tamriel", centre, radius)
        });
        let _ = timed("area_paths", || {
            mallet_engine::area_paths(&options, "Tamriel", Some(centre), radius, &[])
        });
        let _ = timed("area_routes", || {
            mallet_engine::area_routes(
                &options,
                "Tamriel",
                Some(centre),
                radius,
                (&[], &[]),
                (&[], &[]),
            )
        });
        let built = timed("path_build (relay)", || {
            mallet_engine::path_build(&options, &harbour(number as i32))
        });
        let again = timed("path_build (same ask again)", || {
            mallet_engine::path_build(&options, &harbour(number as i32))
        });
        assert_eq!(again.laid, built.laid);
        println!(
            "   -> taken_out {} laid {} reached {} lost {} refusal {:?}",
            built.taken_out,
            built.laid,
            built.reached.len(),
            built.lost.len(),
            built.refusal
        );
        let names: std::collections::BTreeSet<&str> =
            objects.objects.iter().map(|o| o.model.as_str()).collect();
        let at = Instant::now();
        let (mut bytes, mut shapes, mut textures) =
            (0usize, 0usize, std::collections::BTreeSet::new());
        let mut slowest = (0u128, String::new());
        let mut dump: Vec<(String, mallet_core::mesh::LodMesh)> = Vec::new();
        for name in &names {
            let one = Instant::now();
            if let Some(mesh) = mallet_engine::area_mesh(&options, name) {
                if round == "cold" && std::env::var_os("MALLET_DUMP").is_some() {
                    dump.push(((*name).to_owned(), mesh.clone()));
                }
                bytes += serde_json::to_vec(&mesh).unwrap().len();
                shapes += mesh.shapes.len();
                for shape in &mesh.shapes {
                    if let Some(texture) = &shape.texture {
                        textures.insert(texture.clone());
                    }
                }
            }
            let took = one.elapsed().as_millis();
            if took > slowest.0 {
                slowest = (took, (*name).to_owned());
            }
        }
        if let Some(path) = std::env::var_os("MALLET_DUMP").filter(|_| !dump.is_empty()) {
            std::fs::write(path, serde_json::to_vec(&dump).unwrap()).unwrap();
        }
        println!(
            "{:<34} {:>6} ms   {} models, {} shapes, json {} bytes (slowest {} ms: {})",
            "area_mesh, all models in a row",
            at.elapsed().as_millis(),
            names.len(),
            shapes,
            bytes,
            slowest.0,
            slowest.1
        );
        let at = Instant::now();
        let mut total = 0usize;
        for texture in &textures {
            if let Some(url) = mallet_engine::area_texture(&options, texture, 512) {
                total += url.len();
            }
        }
        println!(
            "{:<34} {:>6} ms   {} textures, {} bytes of data URLs",
            "area_texture(512), all in a row",
            at.elapsed().as_millis(),
            textures.len(),
            total
        );
        println!(
            "{:<34} {:>6} ms",
            "whole, one after the other",
            whole.elapsed().as_millis()
        );
    }
}
