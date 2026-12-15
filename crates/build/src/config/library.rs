use serde::Deserialize;

use smplx_sdk::target::TargetKind;

use crate::error::BuildError;

// TOML section name.
pub const LIB_SECTION: &str = "lib";

/// The `[lib]` section of a package's `Simplex.toml`, read when the package is a dependency.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LibConfig {
    /// The targets the package supports. Without the key, the package supports all targets.
    pub targets: Option<Vec<TargetKind>>,
}

impl LibConfig {
    /// Parses the `[lib]` section from TOML source text. If the section is absent, returns
    /// [`LibConfig::default`].
    ///
    /// # Errors
    /// Returns a [`BuildError`] if the source isn't TOML or a target name is unknown.
    pub fn from_source(content: &str) -> Result<Self, BuildError> {
        let table: toml::Table = toml::from_str(content)?;

        match table.get(LIB_SECTION) {
            Some(section) => Ok(section.clone().try_into()?),
            None => Ok(Self::default()),
        }
    }

    /// Whether a project on `target` can use the package.
    #[must_use]
    pub fn supports(&self, target: TargetKind) -> bool {
        self.targets.as_ref().is_none_or(|targets| targets.contains(&target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_every_target_without_the_key() {
        let any = LibConfig::from_source("[build]\nsrc_dir = \"simf\"").unwrap();
        let bitcoin = LibConfig::from_source("[lib]\ntargets = [\"bitcoin\"]").unwrap();

        assert!(any.supports(TargetKind::Elements) && any.supports(TargetKind::Bitcoin));
        assert!(bitcoin.supports(TargetKind::Bitcoin) && !bitcoin.supports(TargetKind::Elements));
        assert!(LibConfig::from_source("[lib]\ntargets = [\"liquid\"]").is_err());
    }
}
