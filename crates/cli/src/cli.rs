use std::env;

use clap::Parser;

use smplx_build::DependencyConfig;

use crate::commands::Command;
use crate::commands::build::Build;
use crate::commands::clean::Clean;
use crate::commands::fmt::Format;
use crate::commands::init::Init;
use crate::commands::install::Install;
use crate::commands::regtest::Regtest;
use crate::commands::test::Test;
use crate::config::error::ConfigError;
use crate::config::{CONFIG_FILENAME, Config};
use crate::error::CliError;

#[derive(Debug, Parser)]
#[command(name = "Simplex")]
#[command(version, about = "A blazingly-fast, ux-first Simplicity development framework")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

impl Cli {
    /// Executes the parsed command and routes it to the corresponding sub-handler.
    ///
    /// # Errors
    /// Returns a `CliError` if loading the configuration fails, an underlying command execution encounters an error,
    /// or if there are file system I/O errors (for example, attempting to initialize over an existing project directory).
    pub fn run(&self) -> Result<(), CliError> {
        match &self.command {
            Command::Init { name, target } => {
                let simplex_conf_path = match name {
                    Some(name) => {
                        let dir = env::current_dir()?.join(name);

                        if dir.exists() {
                            return Err(CliError::Io(std::io::Error::from(std::io::ErrorKind::AlreadyExists)));
                        }

                        std::fs::create_dir_all(&dir)?;
                        dir.join(CONFIG_FILENAME)
                    }
                    None => Config::get_default_path()?,
                };

                Ok(Init::run(simplex_conf_path, *target)?)
            }
            Command::Config => {
                let config_path = Config::get_ancestors_config_path()?;
                let loaded_config = Config::load(config_path)?;

                println!("{loaded_config:#?}");

                Ok(())
            }
            Command::Test { args, flags } => {
                let config_path = Config::get_ancestors_config_path()?;
                let root_dir = Config::get_project_root(&config_path)?;
                let loaded_config = Config::load(config_path)?;

                Ok(Test::run(&root_dir, loaded_config.test, args, flags)?)
            }
            Command::Regtest { flags } => {
                let config_path = Config::get_ancestors_config_path()?;
                let loaded_config = Config::load(config_path)?;
                let target = flags.target.unwrap_or(loaded_config.project.target);
                let mut regtest = loaded_config.regtest;

                regtest.auto_mine |= flags.auto_mine;
                regtest.waterfalls |= flags.waterfalls;
                regtest.block_time = flags.block_time.or(regtest.block_time);

                Ok(Regtest::run(&regtest, target)?)
            }
            Command::Install { deps } => {
                let config_path = Config::get_ancestors_config_path()?;
                let root_dir = Config::get_project_root(&config_path)?;

                DependencyConfig::add_dependency_to(&config_path, deps, &env::current_dir()?)
                    .map_err(ConfigError::from)?;
                let loaded_config = Config::load(config_path)?;

                Ok(Install::run(&root_dir, &loaded_config.dependencies)?)
            }
            Command::Build => {
                let config_path = Config::get_ancestors_config_path()?;
                let root_dir = Config::get_project_root(&config_path)?;
                let loaded_config = Config::load(&config_path)?;

                Ok(Build::run(
                    &root_dir,
                    loaded_config.project.target,
                    &loaded_config.build,
                    &loaded_config.dependencies,
                )?)
            }
            Command::Clean { flags } => {
                let config_path = Config::get_ancestors_config_path()?;
                let root_dir = Config::get_project_root(&config_path)?;
                let loaded_config = Config::load(&config_path)?;

                Ok(Clean::run(&root_dir, &loaded_config.build, flags)?)
            }
            Command::Fmt { opts } => Ok(Format::run(opts)?),
        }
    }
}
