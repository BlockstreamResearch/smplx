use clap::{Args, Subcommand};

use smplx_sdk::target::TargetKind;

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initializes Simplex project.
    Init {
        /// Name of the new project.
        name: Option<String>,
        /// The chain the project targets: `elements` or `bitcoin`.
        #[arg(long)]
        target: Option<TargetKind>,
    },
    /// Prints current Simplex config in use.
    Config,
    /// Spins up a local regtest node and Esplora indexer for the project's target.
    Regtest {
        #[command(flatten)]
        flags: RegtestFlags,
    },
    /// Runs Simplex tests.
    Test {
        #[command(flatten)]
        args: TestArguments,

        #[command(flatten)]
        flags: TestFlags,
    },
    /// Installs a `SimplicityHL` dependency (requires the dep to be a Simplex project)
    /// If `deps` is empty, installs everything from `Simplex.toml`.
    Install {
        /// Dependencies to install, as `<source>` or `<alias>=<source>`.
        /// The bare name `std` pins the latest `SimplicityHL` standard library release.
        #[arg(value_name = "DEP")]
        deps: Vec<String>,
    },
    /// Generates Simplex artifacts for tests and fuzz tests.
    Build,
    /// Removes the project's generated artifacts (`out_dir` directory).
    Clean {
        #[command(flatten)]
        flags: CleanFlags,
    },
    /// Formats the configured `SimplicityHL` source files using simfmt.
    Fmt {
        #[command(flatten)]
        opts: FormatOpts,
    },
}

#[derive(Debug, Args, Clone)]
pub struct RegtestFlags {
    /// Mine a block as soon as transactions arrive in the mempool.
    #[arg(long = "auto-mine")]
    pub auto_mine: bool,
    /// Mine a block when this many seconds pass from the tip.
    #[arg(long = "block-time", value_name = "SECONDS")]
    pub block_time: Option<std::num::NonZeroU64>,
    /// Also start Waterfalls. Elements only.
    #[arg(long = "waterfalls")]
    pub waterfalls: bool,
    /// The target to run, overrides the target from the config.
    #[arg(long = "target", value_name = "elements|bitcoin")]
    pub target: Option<smplx_sdk::target::TargetKind>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Args, Clone)]
pub struct TestArguments {
    /// Space-separated test name filters.
    #[arg(value_name = "FILTER", num_args = 0..)]
    pub filters: Vec<String>,
    /// Integration test target to run.
    #[arg(long = "target")]
    pub target: Option<String>,
    /// Number of tests to run simultaneously.
    #[arg(long = "test-threads")]
    pub test_threads: Option<std::num::NonZeroUsize>,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Args, Clone)]
pub struct TestFlags {
    /// Show detailed output about running tests.
    #[arg(long = "show-output")]
    pub show_output: bool,
    /// Run ignored tests.
    #[arg(long)]
    pub ignored: bool,
    /// Run tests regardless of failure.
    #[arg(long = "no-fail-fast")]
    pub no_fail_fast: bool,
    /// Verbosity level for test output (-v for debug, -vv for trace).
    #[arg(short = 'v', long, action = clap::ArgAction::Count)]
    pub verbose: u8,
    /// Do not print cargo log messages.
    #[arg(short = 'q', long)]
    pub quiet: bool,
    /// Run non-simplex tests (may be used for running plain Rust tests).
    #[arg(long = "no-simplex", conflicts_with_all = ["fuzz", "unit"])]
    pub no_simplex: bool,
    /// Run Simplex fuzz tests.
    #[arg(long = "fuzz", conflicts_with = "unit")]
    pub fuzz: bool,
    /// Run only Simplex unit tests, without a node.
    #[arg(long = "unit")]
    pub unit: bool,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Args, Clone)]
pub struct CleanFlags {
    /// Also remove the dependencies installed in the `deps` directory.
    #[arg(long = "all")]
    pub remove_all: bool,
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Args)]
pub struct FormatOpts {
    /// Path to the file to format.
    #[arg(value_hint = clap::ValueHint::FilePath, value_name = "PATH", num_args(1..))]
    pub files: Vec<std::path::PathBuf>,

    /// Run simfmt in check mode.
    #[arg(long = "check")]
    pub check: bool,

    /// No output printed to stdout.
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,

    /// Use verbose output.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,

    /// List files with differences instead of showing the full diff.
    #[arg(long = "short")]
    pub short: bool,

    /// Options passed directly to simfmt.
    #[arg(id = "simfmt_options", raw = true)]
    pub simfmt_options: Vec<String>,
}
