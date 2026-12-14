use serde::Deserialize;

use smplx_sdk::target::TargetKind;

use crate::error::BuildError;

/// The name of the `[project]` section.
pub const PROJECT_SECTION: &str = "project";

/// The `[project]` section of `Simplex.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ProjectConfig {
    /// The chain the project targets.
    pub target: TargetKind,
}

impl ProjectConfig {
    /// Parses the `[project]` section from TOML source text. If the section is absent, returns
    /// [`ProjectConfig::default`].
    ///
    /// # Errors
    /// Returns a [`BuildError`] if the source isn't TOML or the target name is unknown.
    pub fn from_source(content: &str) -> Result<Self, BuildError> {
        let table: toml::Table = toml::from_str(content)?;

        match table.get(PROJECT_SECTION) {
            Some(section) => Ok(section.clone().try_into()?),
            None => Ok(Self::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_is_loaded_and_defaults_to_elements() {
        let bitcoin = ProjectConfig::from_source("[project]\ntarget = \"bitcoin\"").unwrap();
        let default = ProjectConfig::from_source("[build]\nsrc_dir = \"simf\"").unwrap();

        assert_eq!(bitcoin.target, TargetKind::Bitcoin);
        assert_eq!(default.target, TargetKind::Elements);
        assert!(ProjectConfig::from_source("[project]\ntarget = \"liquid\"").is_err());
    }
}
