mod bitcoin;
/// Core definitions, features, and abstractions for working with Simplicity programs.
pub mod core;
mod elements;
/// Error types and definitions for program compilation, manipulation, and execution failures.
pub mod error;
pub(crate) mod hooks;
/// Buffering of the output of program execution.
pub mod logger;
mod schema;
mod unverified_env;

pub use core::{Program, ProgramTrait};
pub use error::ProgramError;
pub use schema::{ProgramFactory, ProgramSchema};
pub use simplicityhl::tracker::TrackerLogLevel;
pub use unverified_env::UnverifiedEnv;
