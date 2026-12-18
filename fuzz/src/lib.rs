//! What the fuzz targets feed the readers with.
//!
//! The readers live in [`readers`], one function per kind of file, each
//! going through everything the reader offers. `cargo xtask fuzz-smoke`
//! includes the same file and runs it on stable Rust.

pub mod readers;
