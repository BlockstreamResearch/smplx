//! The library that Simplex projects depend on, imported as `simplex`.
//!
//! `simplex init` adds it to a new project as `smplx-std`. Its library name is `simplex`, so code
//! refers to its items as `simplex::...`. It re-exports items from the other Simplex crates:
//!
//! | Items | From | Purpose |
//! | --- | --- | --- |
//! | `program`, `provider`, `signer`, `transaction` and the other SDK modules | `smplx-sdk` | Building, signing and broadcasting transactions that spend from contracts |
//! | [`include_simf!`] | `smplx-macros` | The Rust bindings that `simplex build` generates in `src/artifacts` |
//! | [`TestContext`], [`TestConfig`], [`Outcome`], [`Rejection`], the [`fuzz`](mod@fuzz) module, `#[simplex::test]`, `#[simplex::unit]`, `#[simplex::fuzz]` | `smplx-test`, `smplx-macros` | Integration, unit and fuzz tests that `simplex test` runs |
//! | [`either`], [`simplicityhl`], [`serde`], [`rand`], [`rand_core`] | Their own crates | Types that appear in the APIs above, such as `simplex::either::Either` for an `Either` witness |
//!
//! The test items need the `test` feature, which is on by default. An application that doesn't
//! use the test framework, such as one built for WebAssembly, can depend on `smplx-sdk` alone.
#![warn(missing_docs)]

pub use either;
pub use rand;
pub use rand_core;
pub use serde;
pub use simplicityhl;

pub use smplx_sdk::*;

#[cfg(feature = "test")]
pub use smplx_test::config::TestConfig;
#[cfg(feature = "test")]
pub use smplx_test::context::{ContextMode, FuzzMode, InitMode, RegularMode, TestContext, UnitMode};
#[cfg(feature = "test")]
pub use smplx_test::execution::{Outcome, Rejection};
#[cfg(feature = "test")]
pub use smplx_test::fuzz;

pub use smplx_macros;
pub use smplx_macros::include_simf;
#[cfg(feature = "test")]
pub use smplx_macros::{fuzz, test, unit};
