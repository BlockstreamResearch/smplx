#[path = "bitcoin_types.rs"]
pub mod bitcoin;
pub mod config;
pub mod context;
#[path = "elements_types.rs"]
pub mod elements;
pub mod error;
pub mod execution;
pub mod fuzz;
pub mod macros;
pub mod network_utils;

pub use config::{RpcConfig, TEST_ENV_NAME, TestConfig};
pub use context::{ContextMode, FuzzMode, InitMode, RegularMode, TestContext, UnitMode};
pub use execution::{Outcome, Rejection};
pub use macros::core::SMPLX_TEST_MARKER;
pub use network_utils::NetworkUtils;
