//! Hash maps and sets whose order does not change from run to run.
//!
//! The standard ones start every map with random keys, so a loop over one
//! visits its entries in another order each time the program runs. Where a
//! loop's order decides a tie (the shortest of two equal ways, which of two
//! triangles comes first), two runs on the same input then differ. These use
//! fixed keys: the same inserts give the same order, on any thread.

use std::collections::hash_map::DefaultHasher;
use std::hash::BuildHasherDefault;

/// A hash map that iterates in the same order on every run.
pub(crate) type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<DefaultHasher>>;

/// A hash set that iterates in the same order on every run.
pub(crate) type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<DefaultHasher>>;
