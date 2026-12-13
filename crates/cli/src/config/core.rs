use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use smplx_build::{BuildConfig, CONFIG_FILENAME, DependencyConfig};
use smplx_regtest::RegtestConfig;
use smplx_regtest::config::MAX_BITCOINS_ON_BITCOIN;
use smplx_sdk::bitcoin::BitcoinNetwork;
use smplx_sdk::elements::ElementsNetwork;
use smplx_sdk::target::TargetKind;
use smplx_test::TestConfig;

use super::error::ConfigError;
use super::project::ProjectConfig;

pub const INIT_CONFIG: &str = include_str!("../../assets/Simplex.default.toml");

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    pub project: ProjectConfig,
    pub build: BuildConfig,
    pub dependencies: DependencyConfig,
    pub regtest: RegtestConfig,
    pub test: TestConfig,
}

impl Config {
    /// Retrieves the default path for the configuration by using `std::env::current_dir()`
    ///
    /// # Errors
    /// This function can return a `ConfigError` in the following cases:
    /// - If the current working directory cannot be determined.
    /// - If the `get_path` function encounters an error, processing the retrieved path.
    pub fn get_default_path() -> Result<PathBuf, ConfigError> {
        Self::get_path(std::env::current_dir().map_err(ConfigError::CurrentDir)?)
    }

    /// Finds the nearest `Simplex.toml` in the current directory or its ancestors.
    ///
    /// # Errors
    /// Returns a [`ConfigError`] if the current directory cannot be determined
    /// or no config is found.
    pub fn get_ancestors_config_path() -> Result<PathBuf, ConfigError> {
        let current_dir = Self::get_default_path()?;
        Self::resolve_config_path(&current_dir)
    }

    /// Returns the parent directory of the given config path.
    ///
    /// # Errors
    /// Returns a [`ConfigError`] if the path has no parent directory.
    pub fn get_project_root(config_path: impl AsRef<Path>) -> Result<PathBuf, ConfigError> {
        let config_path = config_path.as_ref();
        let root = config_path
            .parent()
            .ok_or_else(|| ConfigError::InvalidConfigPath(config_path.to_path_buf()))?;

        Ok(root.to_path_buf())
    }

    /// Constructs a complete configuration file path by joining the provided path with the
    /// predefined configuration file name [`CONFIG_FILENAME`].
    ///
    /// # Errors
    /// This function will return an error if the provided `path` cannot be resolved for any reason
    /// that would result in a failure when interacting with path-related operations.
    pub fn get_path(path: impl AsRef<Path>) -> Result<PathBuf, ConfigError> {
        Ok(path.as_ref().join(CONFIG_FILENAME))
    }

    /// Loads a configuration file from a given path and deserializes its contents into a `Config` object.
    ///
    /// # Errors
    /// - `ConfigError::PathIsNotFile`: If the given path is not a file.
    /// - `ConfigError::PathNotExists`: If the given path does not exist.
    /// - `ConfigError::UnableToDeserialize`: If the file's contents cannot be parsed as valid TOML.
    /// - `ConfigError::TargetInTest`: If `[test]` sets `target`, which only `[project]` sets.
    /// - Any other I/O errors that may occur when reading the file.
    pub fn load(path_buf: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path_buf.as_ref().to_path_buf();

        if !path.is_file() {
            return Err(ConfigError::PathIsNotFile(path));
        }

        if !path.exists() {
            return Err(ConfigError::PathNotExists(path));
        }

        Self::parse(&std::fs::read_to_string(path)?)
    }

    /// Parses and validates the config, and gives `[test]` the project's target.
    fn parse(source: &str) -> Result<Self, ConfigError> {
        let table: toml::Table = toml::from_str(source).map_err(ConfigError::UnableToDeserialize)?;

        let sets_test_target = table
            .get("test")
            .and_then(toml::Value::as_table)
            .is_some_and(|test| test.contains_key("target"));

        if sets_test_target {
            return Err(ConfigError::TargetInTest);
        }

        let mut config: Config = table.try_into().map_err(ConfigError::UnableToDeserialize)?;

        config.test.target = config.project.target;

        Self::validate(&config)?;

        Ok(config)
    }

    fn validate(config: &Config) -> Result<(), ConfigError> {
        if let Some(esplora_config) = config.test.esplora.as_ref() {
            Self::validate_network(config.project.target, &esplora_config.network)?;

            let regtest = Self::regtest_network(config.project.target);

            if config.test.rpc.is_some() && esplora_config.network != regtest {
                return Err(ConfigError::NetworkNameUnmatched {
                    expected: regtest,
                    network: esplora_config.network.clone(),
                });
            }
        }

        if let Some(network) = config.test.fuzz.as_ref().and_then(|fuzz| fuzz.network.as_deref()) {
            Self::validate_network(config.project.target, network)?;
        }

        if config.project.target == TargetKind::Bitcoin {
            for bitcoins in [config.regtest.bitcoins, config.test.bitcoins] {
                if bitcoins > MAX_BITCOINS_ON_BITCOIN {
                    return Err(ConfigError::TooManyBitcoins {
                        bitcoins,
                        max: MAX_BITCOINS_ON_BITCOIN,
                    });
                }
            }
        }

        Ok(())
    }

    fn validate_network(target: TargetKind, network: &str) -> Result<(), ConfigError> {
        let network_target = if network.parse::<ElementsNetwork>().is_ok() {
            TargetKind::Elements
        } else {
            network.parse::<BitcoinNetwork>()?;
            TargetKind::Bitcoin
        };

        if network_target != target {
            return Err(ConfigError::NetworkNotOnTarget {
                network: network.to_string(),
                target,
            });
        }

        Ok(())
    }

    const fn regtest_network(target: TargetKind) -> &'static str {
        match target {
            TargetKind::Elements => "ElementsRegtest",
            TargetKind::Bitcoin => "BitcoinRegtest",
        }
    }

    /// Resolves config path by moving through ancestors.
    fn resolve_config_path(current_dir: impl AsRef<Path>) -> Result<PathBuf, ConfigError> {
        let current_dir = current_dir.as_ref();
        let config_path = {
            let path = current_dir
                .ancestors()
                .map(|directory| directory.join(CONFIG_FILENAME))
                .find(|candidate| candidate.is_file());

            if path.is_none() {
                return Err(ConfigError::FailedToFindConfig);
            }

            path.unwrap()
        };

        if config_path.file_name() != Some(OsStr::new(CONFIG_FILENAME)) {
            return Err(ConfigError::InvalidConfigPath(config_path));
        }

        if config_path.is_absolute() {
            Ok(config_path)
        } else {
            Ok(current_dir.join(config_path))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::Path;

    #[test]
    fn discovers_config_in_current_directory() {
        let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/elements");

        let config_path = Config::resolve_config_path(&project_root).expect("config should be discovered");

        assert_eq!(config_path, project_root.join(CONFIG_FILENAME));
    }

    #[test]
    fn discovers_config_from_nested_directory() {
        let project_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/elements");
        let nested_directory = project_root.join("simf/nested/nested_2/imp2");

        let config_path = Config::resolve_config_path(&nested_directory).expect("config should be discovered");

        assert_eq!(config_path, project_root.join(CONFIG_FILENAME));
    }

    #[test]
    fn network_of_another_target_is_rejected() {
        let config: Config = toml::from_str(
            r#"
                [project]
                target = "bitcoin"

                [test.esplora]
                url = "http://localhost:3000"
                network = "ElementsRegtest"
            "#,
        )
        .unwrap();

        assert!(matches!(
            Config::validate(&config),
            Err(ConfigError::NetworkNotOnTarget {
                target: TargetKind::Bitcoin,
                ..
            })
        ));
    }

    #[test]
    fn test_target_is_rejected() {
        let config = Config::parse("[project]\ntarget = \"bitcoin\"").unwrap();

        assert_eq!(config.test.target, TargetKind::Bitcoin);
        assert!(matches!(
            Config::parse("[test]\ntarget = \"bitcoin\""),
            Err(ConfigError::TargetInTest)
        ));
    }

    #[test]
    fn bitcoins_above_the_bitcoin_cap_are_rejected() {
        let config = |bitcoins: u64| -> Config {
            toml::from_str(&format!(
                "[project]\ntarget = \"bitcoin\"\n[regtest]\nbitcoins = {bitcoins}"
            ))
            .unwrap()
        };

        assert!(Config::validate(&config(MAX_BITCOINS_ON_BITCOIN)).is_ok());
        assert!(matches!(
            Config::validate(&config(MAX_BITCOINS_ON_BITCOIN + 1)),
            Err(ConfigError::TooManyBitcoins { .. })
        ));
    }

    #[test]
    fn discovers_nearest_config() {
        let fixtures_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/elements");
        let project_root = fixtures_root.join("deps/math");
        let nested_directory = project_root.join("simf");

        let config_path = Config::resolve_config_path(&nested_directory).expect("config should be discovered");

        assert_eq!(config_path, project_root.join(CONFIG_FILENAME));
    }
}
