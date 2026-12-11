/// The expansions of `#[simplex::test]`, `#[simplex::unit]` and `#[simplex::fuzz]`, and the
/// test-name markers.
pub mod core;

pub use core::{expand_fuzz, expand_test, expand_unit};
