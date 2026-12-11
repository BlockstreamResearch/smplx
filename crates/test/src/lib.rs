//! The test runtime behind `simplex test`: test contexts, their configuration, regtest
//! utilities and the fuzz engine.
//!
//! Projects use it through `smplx-std`, as `simplex::TestContext` and the `#[simplex::test]`,
//! `#[simplex::unit]` and `#[simplex::fuzz]` attributes, rather than depending on this crate
//! directly.
//!
//! `simplex test` reads the `[test]` section of `Simplex.toml` into a [`TestConfig`], writes it to
//! a file, and runs the project's tests with nextest (`smplx-nextest`), naming that file in
//! [`TEST_ENV_NAME`]. Each `#[simplex::test]` function receives a [`TestContext`] built from it,
//! with its own regtest node unless the configuration names an external network. Use
//! [`TestContext::get_network_utils`] to mine blocks on that node. A `#[simplex::unit]` function
//! receives a context in [`UnitMode`], which runs programs locally without a node and reports each
//! result as an [`Outcome`].
#![warn(missing_docs)]

/// The `[test]` section of `Simplex.toml`.
pub mod config;
/// [`TestContext`], what a test function receives, and its modes.
pub mod context;
/// Errors from setting up a test context, from running a program in a unit test, and from
/// [`NetworkUtils`].
pub mod error;
pub mod execution;
pub mod fuzz;
/// The code behind `#[simplex::test]`, `#[simplex::unit]` and `#[simplex::fuzz]`, used by
/// `smplx-macros`.
pub mod macros;
/// [`NetworkUtils`], for controlling a test's regtest node.
pub mod network_utils;

pub use config::{RpcConfig, TEST_ENV_NAME, TestConfig};
pub use context::{ContextMode, FuzzMode, InitMode, RegularMode, TestContext, UnitMode};
pub use execution::{Outcome, Rejection};
pub use macros::core::SMPLX_TEST_MARKER;
pub use network_utils::NetworkUtils;
