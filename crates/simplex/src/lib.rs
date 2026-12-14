//! The library Simplex projects depend on, as `smplx-std`, imported as `simplex`.
//!
//! The library re-exports the SDK, the `include_simf!` macro and, with the default `test` feature,
//! the test framework. The per-target types live in [`elements`] and [`bitcoin`].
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

/// Bitcoin model types, the generic types and test modes on Bitcoin.
pub mod bitcoin {
    pub use smplx_sdk::bitcoin::*;
    #[cfg(feature = "test")]
    pub use smplx_test::bitcoin::*;
}

/// Elements model types, the generic types and test modes on Elements.
pub mod elements {
    pub use smplx_sdk::elements::*;
    #[cfg(feature = "test")]
    pub use smplx_test::elements::*;
}
