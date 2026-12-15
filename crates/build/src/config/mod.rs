pub mod build;
pub mod dependency;
#[cfg(feature = "full")]
mod dependency_arg;
pub mod library;
pub mod project;

pub use build::{BuildConfig, CONFIG_FILENAME};
pub use dependency::{DEFAULT_DEPENDENCY_DIR, Dependency, DependencyConfig, GitRef};
pub use library::LibConfig;
pub use project::ProjectConfig;
