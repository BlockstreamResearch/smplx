/// Core definitions, features, and abstractions for working with Simplicity programs.
pub mod core;
mod elements;
/// Error types and definitions for program compilation, manipulation, and execution failures.
pub mod error;
/// Buffering of the output of program execution.
pub mod logger;
mod unverified_env;

pub use core::{Program, ProgramFactory, ProgramSchema, ProgramTrait};
pub use error::ProgramError;
pub use simplicityhl::tracker::TrackerLogLevel;
pub use unverified_env::UnverifiedEnv;
