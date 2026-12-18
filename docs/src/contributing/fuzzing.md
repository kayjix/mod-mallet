# Fuzzing the readers

Every reader of a file Mod Mallet does not write (plugins, archives,
meshes, navigation meshes, textures, compiled scripts, string tables, mod
installers, Steam's key-value files) must return an error or leave out what
it cannot read, and never panic, run away or allocate what a size field
claims ([ADR 0013](../adr/0013-untrusted-input.md)). Each has property tests
in its own crate. On top of them, two ways feed them damaged input.

Both go through the same functions, `fuzz/src/readers.rs`: one per kind of
file, each handing the bytes to every reader of that kind and using what
comes back. A reader that is added or gets a new entry point is added there.

| Kind | Readers it reaches |
|---|---|
| `plugin` | plugin records (all read requests), navigation mesh and map records |
| `bsa`, `ba2` | the archive's listing and directory, every file unpacked |
| `nif` | texture names, kind, blocks, collision, shapes, bones |
| `navmesh` | the navigation mesh field in both layouts, the writer's parts, the split layout of older games |
| `steam_stats` | Steam's binary key-values, the schema and the stats |
| `fomod` | the installer's text decoding and its description |
| `dds` | the size and the levels of a texture |
| `small_files` | compiled scripts, string tables, materials |

## The quick check: `cargo xtask fuzz-smoke`

Runs on stable Rust and is part of `cargo xtask ci`. Each reader gets 20,000
inputs: the synthetic files the tests are built from, damaged in many ways
(flipped bits, awkward numbers over sizes and counts, cut or spliced bytes),
and random bytes. The numbers come from fixed seeds, so a failure repeats.
It takes about five seconds in all in a debug build. A panic or an input
that keeps a reader busy for two seconds fails the run, and the input is kept
under `target/fuzz-smoke/`.

- `--inputs N` and `--seed N` run longer or differently; a release build does
  600,000 inputs per reader in about twelve seconds.
- `--write-seeds <folder>` writes the starting files as a corpus for the real
  fuzzer, one folder per target.

## The real fuzzer: `fuzz/`

The crate `fuzz/` holds one `cargo-fuzz` target per kind. It is **not a
member of the workspace** (the root `Cargo.toml` excludes it and it has a
workspace of its own): libFuzzer needs a nightly compiler, the rest of the
project builds on stable. A workspace crate cannot inherit versions from
outside the workspace, so `libfuzzer-sys` is named in `fuzz/Cargo.toml`
itself. `cargo deny` checks it apart (`cargo deny --manifest-path fuzz/Cargo.toml check`, a second step of `cargo xtask ci`), which is why `deny.toml` allows the license NCSA of libFuzzer's runtime; nothing from it ships. The
architecture check (`xtask/src/architecture.rs`) reads its manifest and lets
it depend on the reader crates only.

```text
rustup toolchain install nightly
cargo install --locked cargo-fuzz
cargo xtask fuzz-smoke --write-seeds fuzz/corpus
cd fuzz
cargo +nightly fuzz run plugin fuzz/corpus/plugin -- -max_total_time=60
```

`cargo +nightly check --bins` in `fuzz/` tells that the targets still build.
`fuzz/corpus/`, `fuzz/artifacts/` (where a crash is kept) and `fuzz/target/`
are not in git. A crash is fixed in the reader (an error or a skipped entry,
never a panic) with a regression test in the reader's own crate.

On Windows the fuzzer needs the AddressSanitizer runtime of Visual Studio
(the component *C++ AddressSanitizer*); without it the targets compile but
do not link (`clang_rt.asan_dynamic_runtime_thunk-x86_64.lib`, and with
`-s none` the missing `__start___sancov_cntrs`). Linux and macOS need
nothing more. The smoke test is what runs everywhere.

## Open

- The libFuzzer targets have not run for a full minute each on any machine
  yet: this one lacks the AddressSanitizer runtime. Installing the Visual
  Studio component, or running them on Linux, would do it.
- The workflow `.github/workflows/fuzz.yml` (Linux, nightly Rust, every Monday and on request) writes the starting files, builds every target and runs each for 60 seconds, keeping `fuzz/artifacts` if one crashes. It is not part of the workflow that runs on every push, which has the smoke test. It has not run on GitHub yet.
