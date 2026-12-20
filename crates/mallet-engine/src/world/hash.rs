//! A small, fixed hash for fingerprints (ADR 0124).
//!
//! The fingerprints are written to disk and compared across runs and
//! versions, so the hash must never change with the standard library. This
//! is FNV-1a with 128 bits: not safe against someone who builds collisions,
//! which nobody has a reason to do against a cache of one's own files.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// A 128-bit hash, written as 32 hexadecimal digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Hash128(pub u128);

impl fmt::Debug for Hash128 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

impl fmt::Display for Hash128 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:032x}", self.0)
    }
}

impl Serialize for Hash128 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hash128 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        u128::from_str_radix(&text, 16)
            .map(Hash128)
            .map_err(serde::de::Error::custom)
    }
}

/// Feeds values into a [`Hash128`]. Every value is written with its length
/// or a tag, so that `("ab", "c")` and `("a", "bc")` differ.
#[derive(Clone)]
pub struct Hasher128(u128);

impl Default for Hasher128 {
    fn default() -> Self {
        Self(OFFSET)
    }
}

impl Hasher128 {
    /// A hasher that has seen nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn byte(&mut self, byte: u8) {
        self.0 ^= u128::from(byte);
        self.0 = self.0.wrapping_mul(PRIME);
    }

    /// Adds raw bytes.
    pub fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        for &byte in bytes {
            self.byte(byte);
        }
        self
    }

    /// Adds a number.
    pub fn number(&mut self, value: u64) -> &mut Self {
        self.bytes(&value.to_le_bytes())
    }

    /// Adds a signed number.
    pub fn int(&mut self, value: i64) -> &mut Self {
        self.bytes(&value.to_le_bytes())
    }

    /// Adds a text, with its length.
    pub fn text(&mut self, value: &str) -> &mut Self {
        self.number(value.len() as u64);
        self.bytes(value.as_bytes())
    }

    /// Adds another hash.
    pub fn hash(&mut self, value: Hash128) -> &mut Self {
        self.bytes(&value.0.to_le_bytes())
    }

    /// The hash of what was added.
    #[must_use]
    pub fn finish(&self) -> Hash128 {
        Hash128(self.0)
    }
}

/// Combines hashes without regard to their order: the sum of their
/// mixtures. Used for sets whose order is not part of their meaning.
#[must_use]
pub fn unordered(parts: impl IntoIterator<Item = Hash128>) -> Hash128 {
    let mut sum: u128 = 0;
    let mut count: u64 = 0;
    for part in parts {
        let mut hasher = Hasher128::new();
        hasher.hash(part);
        sum = sum.wrapping_add(hasher.finish().0);
        count += 1;
    }
    let mut hasher = Hasher128::new();
    hasher.number(count).hash(Hash128(sum));
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_delimited() {
        let mut a = Hasher128::new();
        a.text("ab").text("c");
        let mut b = Hasher128::new();
        b.text("a").text("bc");
        assert_ne!(a.finish(), b.finish());
    }

    #[test]
    fn the_hash_is_fixed() {
        // Written to disk: this value must never change.
        let mut hasher = Hasher128::new();
        hasher.text("mallet");
        assert_eq!(
            hasher.finish().to_string(),
            "f9876d87480024ea82f33ee0761d65f8"
        );
        assert_eq!(Hasher128::new().finish().0, OFFSET);
        // The published FNV-1a 128 value of the byte "a": the algorithm
        // itself, apart from how texts are framed.
        assert_eq!(
            Hasher128::new().bytes(b"a").finish().to_string(),
            "d228cb696f1a8caf78912b704e4a8964"
        );
    }

    #[test]
    fn unordered_ignores_order() {
        let a = Hasher128::new().text("a").finish();
        let b = Hasher128::new().text("b").finish();
        assert_eq!(unordered([a, b]), unordered([b, a]));
        assert_ne!(unordered([a, b]), unordered([a, a]));
    }

    #[test]
    fn serde_round_trip() {
        let hash = Hasher128::new().text("x").finish();
        let json = serde_json::to_string(&hash).unwrap_or_default();
        let back: Result<Hash128, _> = serde_json::from_str(&json);
        assert_eq!(back.ok(), Some(hash));
    }
}
