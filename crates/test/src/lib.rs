//! The test framework behind `simplex test`: the test context, its config, unit runs and the fuzz
//! engine.
//!
//! Projects use the framework through `smplx-std`, as `simplex::elements::TestContext` or
//! `simplex::bitcoin::TestContext` and the `#[simplex::test]`, `#[simplex::unit]` and
//! `#[simplex::fuzz]` attributes.
#![warn(missing_docs)]

/// The test modes, context and fuzz types on Bitcoin.
#[path = "bitcoin_types.rs"]
pub mod bitcoin;
/// The `[test]` section of `Simplex.toml`.
pub mod config;
/// The test context and its modes.
pub mod context;
/// The test modes, context and fuzz types on Elements.
#[path = "elements_types.rs"]
pub mod elements;
/// Test errors.
pub mod error;
pub mod execution;
pub mod fuzz;
/// The expansion of the test attributes, used by `smplx-macros`.
pub mod macros;
/// Block mining on a regtest node.
pub mod network_utils;

pub use config::{RpcConfig, TEST_ENV_NAME, TestConfig};
pub use context::{ContextMode, FuzzMode, InitMode, RegularMode, TestContext, UnitMode};
pub use execution::{Outcome, Rejection};
pub use macros::core::SMPLX_TEST_MARKER;
pub use network_utils::NetworkUtils;
