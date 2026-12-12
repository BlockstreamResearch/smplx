use serde::Deserialize;

use smplx_sdk::target::TargetKind;

/// The `[project]` section of `Simplex.toml`.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    /// The chain the project targets.
    pub target: TargetKind,
}
