//! One function per kind of file: it hands arbitrary bytes to every reader
//! of that kind and does something with what comes back, so that a reader
//! that panics, runs away or allocates what a size field claims is found.
//!
//! The fuzz targets in `fuzz_targets/` call these, and `cargo xtask
//! fuzz-smoke` includes this file as it is. The readers must return an
//! error or leave out what they cannot read (ADR 0013); none of these
//! functions may panic either.

use std::io::Cursor;

use mallet_formats_bethesda::plugin::{self, Record, Request, Subrecord};
use mallet_formats_bethesda::{ba2, bsa, dds, material, navi, navmesh, nif, nif_collision};
use mallet_formats_bethesda::{nif_geometry, pex, strings};
use mallet_game_bethesda::steam_stats;

/// The record types of the plugins the engine reads most.
const SIGNATURES: &[plugin::Signature] = &[
    *b"NPC_", *b"WEAP", *b"ARMO", *b"ARMA", *b"RACE", *b"OTFT", *b"LVLI", *b"STAT", *b"CELL",
    *b"WRLD", *b"REFR", *b"ACHR", *b"NAVM", *b"NAVI", *b"DOOR", *b"LAND", *b"LTEX", *b"TXST",
    *b"SCPT", *b"QUST",
];

/// A plugin (`.esp`, `.esm`, `.esl`), read in the ways the engine reads it,
/// and the navigation meshes and maps found in it.
pub fn plugin(data: &[u8]) {
    let flat = Request {
        flat: SIGNATURES,
        ..Request::default()
    };
    if let Ok(read) = plugin::read_request(&mut Cursor::new(data), &flat) {
        for record in &read.records {
            use_record(record);
        }
    }
    let nested = Request {
        flat: &[],
        nested: SIGNATURES,
        nested_records: SIGNATURES,
        nested_overrides: SIGNATURES,
    };
    let mut seen = 0_usize;
    let _ = plugin::read_request_versions(
        &mut Cursor::new(data),
        &nested,
        &|group| group.group_type < 10,
        &mut |header, record, _version| {
            seen = seen.saturating_add(record.subrecords.len());
            let _ = plugin::resolve_form_id(record.form_id, &header.masters, "fuzz");
            use_record(&record);
        },
    );
    let _ = seen;
}

/// What the engine does with a navigation mesh or map record.
fn use_record(record: &Record) {
    let _ = navmesh::record_geometry(record);
    let _ = navmesh::record_door_triangles(record);
    let _ = navi::Navi::read(record);
    for subrecord in &record.subrecords {
        let _ = plugin::zstring(&subrecord.data);
    }
}

/// A Skyrim or Fallout 4 archive, `.bsa`: its directory, its listing and
/// the first 64 files it names, unpacked from where the archive says it is.
pub fn bsa(data: &[u8]) {
    let _ = bsa::listing_len(data);
    let _ = bsa::parse_listing(data);
    let Ok(directory) = bsa::parse_directory(data) else {
        return;
    };
    for entry in directory.entries.iter().take(64) {
        let start = usize::try_from(entry.offset).unwrap_or(usize::MAX);
        let len = usize::try_from(entry.size).unwrap_or(usize::MAX);
        let stored = data
            .get(start..)
            .map_or(&[][..], |rest| rest.get(..len).unwrap_or(rest));
        let _ = bsa::unpack(stored, entry, &directory);
    }
}

/// A Fallout 4 archive, `.ba2`: as [`bsa`], also read through a reader.
pub fn ba2(data: &[u8]) {
    let _ = ba2::parse_listing(data);
    let _ = ba2::read_directory(&mut Cursor::new(data));
    let Ok(directory) = ba2::parse_directory(data) else {
        return;
    };
    for entry in directory.entries.iter().take(64) {
        let start = usize::try_from(entry.offset).unwrap_or(usize::MAX);
        let len = usize::try_from(entry.size).unwrap_or(usize::MAX);
        let stored = data
            .get(start..)
            .map_or(&[][..], |rest| rest.get(..len).unwrap_or(rest));
        let _ = ba2::unpack(stored, entry, &directory);
        let _ = ba2::read_file(&mut Cursor::new(data), entry, &directory);
    }
}

/// A mesh, `.nif`: the textures it names, its kind, its blocks, its
/// collision and its shapes.
pub fn nif(data: &[u8]) {
    let _ = nif::texture_paths(data);
    let _ = nif::read_texture_paths(&mut Cursor::new(data));
    let _ = nif::read_surface_textures(&mut Cursor::new(data));
    let _ = nif::variant(data);
    let _ = nif::block_kinds(data);
    let _ = nif_collision::collision(data);
    let _ = nif_geometry::shapes(data);
    let _ = nif_geometry::bones(data);
}

/// The `NVNM` field of a navigation mesh, every way the engine reads it,
/// and a record made of the data's pieces for the layouts that keep a mesh
/// in several fields.
pub fn navmesh(data: &[u8]) {
    // The fields a record of a navigation mesh keeps its parts in; the low bits
    // of a piece's first byte pick one.
    const FIELDS: [&[u8; 4]; 8] = [
        b"NVNM", b"NVVX", b"NVTR", b"NVEX", b"NVDP", b"DATA", b"NVCA", b"NVGD",
    ];
    let _ = navmesh::doors(data);
    let _ = navmesh::door_triangles(data);
    let _ = navmesh::geometry(data);
    if let Some(parsed) = mallet_formats_bethesda::navmesh_write::NavmeshData::read(data) {
        let mut parsed = parsed;
        for id in parsed.form_ids_mut() {
            *id = id.wrapping_add(1);
        }
        let _ = parsed.write();
    }
    // One record per way of cutting the data: the first byte of a piece
    // says which field it is and how long it is.
    let mut subrecords = Vec::new();
    let mut rest = data;
    while let Some((&head, tail)) = rest.split_first() {
        let len = usize::from(head >> 3).min(tail.len());
        let (piece, after) = tail.split_at(len);
        let signature = FIELDS
            .get(usize::from(head & 7))
            .copied()
            .copied()
            .unwrap_or(*b"NVNM");
        subrecords.push(Subrecord {
            signature,
            data: piece.to_vec(),
        });
        rest = after;
    }
    use_record(&Record {
        signature: *b"NAVM",
        form_id: 0,
        flags: 0,
        subrecords,
        groups: Vec::new(),
    });
}

/// Steam's binary key-value files: the stats and the schema of a game.
pub fn steam_stats(data: &[u8]) {
    let roots = steam_stats::parse(data);
    let _ = steam_stats::schema_achievements(&roots);
    let _ = steam_stats::count(&roots, &roots);
    let half = data.len() / 2;
    let (schema, stats) = data.split_at(half);
    let _ = steam_stats::count(&steam_stats::parse(schema), &steam_stats::parse(stats));
}

/// A mod installer's description, `ModuleConfig.xml`, as bytes of any
/// encoding.
pub fn fomod(data: &[u8]) {
    let text = mallet_format_fomod::decode(data);
    let _ = mallet_format_fomod::parse_installer(&text);
    let _ = mallet_format_fomod::parse(&String::from_utf8_lossy(data));
}

/// A texture, `.dds`: its size and every level it claims to have.
pub fn dds(data: &[u8]) {
    let _ = dds::size(data);
    // A claimed size of tens of thousands of pixels a side would only
    // measure the allocator; cap what is decoded at a size that is real.
    if let Ok(size) = dds::size(data)
        && u64::from(size.width) * u64::from(size.height) > 4096 * 4096
    {
        return;
    }
    for level in 0..3 {
        let _ = dds::decode_level(data, level);
    }
}

/// The smaller formats: a compiled script, a string table and a material.
pub fn small_files(data: &[u8]) {
    let _ = pex::read_script(data);
    let _ = strings::parse_strings(data);
    let _ = material::main_texture(data);
}
