use std::path::PathBuf;
use std::process::Stdio;

use smplx_sdk::global::Verbosity;
use smplx_test::{TestConfig, smplx_test_marker};

use super::core::{TestArguments, TestFlags};
use super::error::CommandError;

/// Nextest filter expression that selects only Simplex tests.
const SMPLX_NEXTEST_DSL_TEST_MARKER: &str = concat!("test(/", smplx_test_marker!(), "$/)");
const SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER: &str = concat!("test(/", smplx_test_marker!(fuzz), "$/)");
const SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER: &str = concat!("test(/", smplx_test_marker!(unit), "$/)");
const DEFAULT_THREADS_NUMBER: usize = 1;

pub struct Test {}

impl Test {
    /// Runs tests based on the given configuration, filter, and flags.
    ///
    /// # Errors
    /// Returns a `CommandError` if building the cache filename fails, writing the config to file fails, or running the system process fails.
    ///
    /// # Panics
    /// Panics if the output of the cargo test command is not valid UTF-8.
    pub fn run(mut config: TestConfig, args: &TestArguments, flags: &TestFlags) -> Result<(), CommandError> {
        let cache_path = Self::get_test_config_cache_name()?;

        if flags.verbose > Verbosity::MAX_VERBOSITY_LEVEL {
            return Err(CommandError::BadVerbosityMode(flags.verbose));
        }

        config.verbosity = std::cmp::max(config.verbosity, Verbosity::new(flags.verbose));

        config.to_file(&cache_path)?;

        let mut cargo_nextest_command = Self::build_cargo_nextest_command(&cache_path, args, flags);

        let output = cargo_nextest_command.output()?;

        match output.status.code() {
            Some(code) => {
                println!("Exit Status: {code}");

                if code == 0 {
                    println!("{}", String::from_utf8(output.stdout).unwrap());
                }
            }
            None => {
                println!("Process terminated.");
            }
        }

        Self::result_from_status(output.status)
    }

    fn result_from_status(status: std::process::ExitStatus) -> Result<(), CommandError> {
        match status.code() {
            Some(0) => Ok(()),
            Some(code) => Err(CommandError::TestFailed(code)),
            None => Err(CommandError::TestProcessTerminated),
        }
    }

    fn build_cargo_nextest_command(
        cache_path: &PathBuf,
        args: &TestArguments,
        flags: &TestFlags,
    ) -> std::process::Command {
        let mut cargo_nextest_command = std::process::Command::new("smplx-nextest");
        cargo_nextest_command.arg("nextest");
        cargo_nextest_command.arg("run");

        cargo_nextest_command.args(Self::build_cargo_nextest_args(args, flags));
        cargo_nextest_command.args(Self::build_test_bin_flags(flags));

        cargo_nextest_command
            .env(smplx_test::TEST_ENV_NAME, cache_path)
            .stdin(Stdio::inherit())
            .stderr(Stdio::inherit())
            .stdout(Stdio::inherit());

        cargo_nextest_command
    }

    fn build_cargo_nextest_args(args: &TestArguments, flags: &TestFlags) -> Vec<String> {
        let mut cargo_nextest_args = Vec::new();

        if !args.filters.is_empty() {
            cargo_nextest_args.extend(args.filters.iter().cloned());
        }

        cargo_nextest_args.push("--filterset".into());

        let dsl_marker = if flags.no_simplex {
            format!(
                "not {SMPLX_NEXTEST_DSL_TEST_MARKER} and not {SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER} and not {SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER}"
            )
        } else if flags.fuzz {
            SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER.into()
        } else if flags.unit {
            SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER.into()
        } else {
            format!("({SMPLX_NEXTEST_DSL_TEST_MARKER} or {SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER})")
        };

        if let Some(target) = &args.target {
            cargo_nextest_args.push(format!("binary({target}) and {dsl_marker}"));
        } else {
            cargo_nextest_args.push(dsl_marker);
        }

        cargo_nextest_args.extend(Self::build_cargo_nextest_flags(args, flags));

        cargo_nextest_args
    }

    fn build_cargo_nextest_flags(args: &TestArguments, flags: &TestFlags) -> Vec<String> {
        let mut cargo_nextest_flags = Vec::new();

        if flags.no_fail_fast {
            cargo_nextest_flags.push("--no-fail-fast".into());
        }

        if flags.quiet {
            cargo_nextest_flags.push("--cargo-quiet".into());
        }

        if flags.show_output {
            cargo_nextest_flags.push("--verbose".into());
        }

        if flags.verbose == 0 {
            // `--test-threads` flag is ignored by nextest when `--no-capture` is enabled
            cargo_nextest_flags.push("--test-threads".into());
            cargo_nextest_flags.push(
                args.test_threads
                    .unwrap_or(std::num::NonZeroUsize::new(DEFAULT_THREADS_NUMBER).unwrap())
                    .to_string(),
            );
        } else {
            if args.test_threads.is_some() {
                println!("warning: --test-threads is ignored when -v or -vv is provided");
            }

            cargo_nextest_flags.push("--no-capture".into());
        }

        cargo_nextest_flags
    }

    fn build_test_bin_flags(flags: &TestFlags) -> Vec<String> {
        let mut test_bin_args = Vec::new();

        if flags.ignored {
            test_bin_args.push("--ignored".into());
        }

        if !test_bin_args.is_empty() {
            test_bin_args.insert(0, "--".into());
        }

        test_bin_args
    }

    fn get_test_config_cache_name() -> Result<PathBuf, CommandError> {
        const TARGET_DIR_NAME: &str = "target";
        const SIMPLEX_CACHE_DIR_NAME: &str = "simplex";
        const SIMPLEX_TEST_CONFIG_NAME: &str = "simplex_test_config.toml";

        let cwd = std::env::current_dir()?;

        Ok(cwd
            .join(TARGET_DIR_NAME)
            .join(SIMPLEX_CACHE_DIR_NAME)
            .join(SIMPLEX_TEST_CONFIG_NAME))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use clap::Parser;

    use super::{
        SMPLX_NEXTEST_DSL_TEST_MARKER, SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER, SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER, Test,
    };
    use crate::Cli;
    use crate::commands::core::{TestArguments, TestFlags};
    use crate::commands::error::CommandError;

    fn test_arguments() -> TestArguments {
        TestArguments {
            filters: Vec::new(),
            target: None,
            test_threads: None,
        }
    }

    fn test_flags() -> TestFlags {
        TestFlags {
            show_output: false,
            ignored: false,
            no_fail_fast: false,
            verbose: 0,
            quiet: false,
            no_simplex: false,
            fuzz: false,
            unit: false,
        }
    }

    fn filter(args: &TestArguments, flags: &TestFlags) -> String {
        let args = Test::build_cargo_nextest_args(args, flags);
        let filter_index = args.iter().position(|arg| arg == "--filterset").unwrap() + 1;

        args[filter_index].clone()
    }

    #[test]
    fn default_filter_selects_regular_and_unit_tests() {
        let mut args = test_arguments();

        assert_eq!(
            filter(&args, &test_flags()),
            format!("({SMPLX_NEXTEST_DSL_TEST_MARKER} or {SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER})")
        );

        args.target = Some("basic".into());

        assert_eq!(
            filter(&args, &test_flags()),
            format!("binary(basic) and ({SMPLX_NEXTEST_DSL_TEST_MARKER} or {SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER})")
        );
    }

    #[test]
    fn no_simplex_filter_excludes_all_simplex_tests() {
        let mut flags = test_flags();
        flags.no_simplex = true;

        assert_eq!(
            filter(&test_arguments(), &flags),
            format!(
                "not {SMPLX_NEXTEST_DSL_TEST_MARKER} and not {SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER} and not {SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER}"
            )
        );
    }

    #[test]
    fn fuzz_filter_selects_only_fuzz_tests() {
        let mut flags = test_flags();
        flags.fuzz = true;

        assert_eq!(filter(&test_arguments(), &flags), SMPLX_NEXTEST_FUZZ_DSL_TEST_MARKER);
    }

    #[test]
    fn unit_filter_selects_only_unit_tests() {
        let mut flags = test_flags();
        flags.unit = true;

        assert_eq!(filter(&test_arguments(), &flags), SMPLX_NEXTEST_UNIT_DSL_TEST_MARKER);
    }

    #[test]
    fn selection_flags_conflict() {
        for pair in [
            ["--no-simplex", "--fuzz"],
            ["--no-simplex", "--unit"],
            ["--fuzz", "--unit"],
        ] {
            let error = Cli::try_parse_from(["simplex", "test", pair[0], pair[1]]).unwrap_err();

            assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict, "{pair:?}");
        }
    }

    #[test]
    fn successful_test_process_returns_ok() {
        let status = std::process::ExitStatus::from_raw(0);

        assert!(Test::result_from_status(status).is_ok());
    }

    #[test]
    fn failed_test_process_returns_a_command_error() {
        let status = std::process::ExitStatus::from_raw(7 << 8);

        assert!(matches!(
            Test::result_from_status(status),
            Err(CommandError::TestFailed(7))
        ));
    }

    #[test]
    fn terminated_test_process_returns_a_command_error() {
        let status = std::process::ExitStatus::from_raw(15);

        assert!(matches!(
            Test::result_from_status(status),
            Err(CommandError::TestProcessTerminated)
        ));
    }
}
