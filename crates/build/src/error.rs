use std::io;
use std::path::PathBuf;

use smplx_sdk::target::TargetKind;

#[cfg(feature = "full")]
use globwalk::GlobError;

#[cfg(feature = "full")]
use crate::CONFIG_FILENAME;

/// Neutral validation error for a single dependency declaration.
///
/// Returned by `DependencyConfig::validate` so it stays decoupled from any
/// specific crate's error type. Each caller converts it into their own variant.
#[derive(thiserror::Error, Debug)]
pub enum DependencyValidationError {
    #[error("Invalid dependency '{0}': you must specify either a 'path' or a 'git' repository")]
    Missing(String),

    #[error("Invalid dependency '{0}': cannot specify both 'path' and 'git', choose one")]
    Conflicting(String),

    #[error("Invalid dependency '{0}': `path` cannot be combined with git-only fields (rev/tag/branch/package)")]
    PathWithGitField(String),

    #[error("Invalid dependency '{0}': only one of `rev`, `tag`, `branch` may be set")]
    ConflictingGitRef(String),

    #[error("Invalid dependency '{name}': `{field}` must not start with '-' (got '{value}')")]
    DashPrefixed {
        name: String,
        field: &'static str,
        value: String,
    },

    #[error(
        "Invalid dependency '{name}': `package` must be a relative directory inside the repository without `.`/`..` segments or glob characters (got '{value}')"
    )]
    InvalidPackage { name: String, value: String },
}

#[cfg(feature = "full")]
/// Errors produced while editing [`CONFIG_FILENAME`] to add or modify a dependency.
#[derive(thiserror::Error, Debug)]
pub enum TomlEditError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    #[error("failed to parse `{path}` for editing: {source}")]
    UnableToEdit {
        path: PathBuf,
        source: toml_edit::TomlError,
    },

    #[error("`[dependencies]` in `{CONFIG_FILENAME}` is not a table")]
    MalformedDependenciesTable,

    #[error("malformed dependency `{0}` (expected `<source>` or `<alias>=<source>`)")]
    MalformedDep(String),

    #[error("dependency alias `{0}` must be letters, digits and `_`, not start with a digit, and not be a keyword")]
    InvalidAlias(String),

    #[error("dependency `{0}` already exists")]
    DuplicateAlias(String),

    #[error("failed to list the tags of `{url}`: {reason}")]
    RemoteTags { url: String, reason: String },

    #[error("`{0}` publishes no release tag")]
    NoTags(String),
}

#[derive(thiserror::Error, Debug)]
pub enum BuildError {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    #[cfg(feature = "full")]
    #[error("failed to serialize metadata: {0}")]
    MetadataSerialization(#[from] serde_json::Error),

    #[cfg(feature = "full")]
    #[error("Glob error: {0}")]
    Glob(#[from] GlobError),

    #[error("Failed to deserialize config: '{0}'")]
    ConfigDeserialize(#[from] toml::de::Error),

    #[error("Invalid generation path: '{0}'")]
    GenerationPath(String),

    #[error("out_dir '{0}' holds the project, or holds or sits inside its src_dir")]
    OutDirOverlapsSources(PathBuf),

    #[error("Two sources in '{dir}' become the module '{name}' of the bindings, so one of them must be renamed")]
    DuplicateModule { name: String, dir: PathBuf },

    #[error("Directory '{name}' in '{path}' must be a Rust identifier to become a module of the bindings")]
    InvalidModuleName { name: String, path: PathBuf },

    #[error("'{path}' has no Rust bindings: {message}")]
    Bindings { path: PathBuf, message: String },

    #[error("Failed to extract content from path, err: '{0}'")]
    FailedToExtractContent(io::Error),

    #[error("Failed to parse source '{path}': {error}")]
    SourceParse { path: PathBuf, error: String },

    #[error("Failed to generate file: {0}")]
    GenerationFailed(String),

    #[error(
        "Failed to resolve correct relative path for include_simf! macro, root_dir: '{root_dir:?}', simf_file: '{simf_file:?}'"
    )]
    FailedToFindCorrectRelativePath { root_dir: PathBuf, simf_file: PathBuf },

    #[error("Failed to find prefix for a file: {0}")]
    NoBasePathForGeneration(#[from] std::path::StripPrefixError),

    #[error(transparent)]
    DependencyValidation(#[from] DependencyValidationError),

    #[error("Dependency '{dep_name}' is missing its configuration manifest at: {expected_path}")]
    MissingDependencyConfig { dep_name: String, expected_path: PathBuf },

    #[error("{0}")]
    PathCanonicalization(String),

    #[error("Failed to build dependency map: {0}")]
    DependencyMap(String),

    #[error(
        "Dependency '{dep_name}' src_dir resolves outside its package: '{source_dir}' (package root: '{package_root}')"
    )]
    DependencySourceOutsidePackage {
        dep_name: String,
        package_root: PathBuf,
        source_dir: PathBuf,
    },

    #[error("Failed to flatten program: {0}")]
    Flattening(String),

    #[error("Failed to dry run the program: {0}")]
    DryRun(String),

    #[error("Invalid git repository URL: '{0}'")]
    InvalidGitUrl(String),

    #[error(
        "Dependency '{dependency}' doesn't support the project's target `{target}`, only: {}",
        .supported.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
    )]
    TargetNotSupported {
        dependency: String,
        target: TargetKind,
        supported: Vec<TargetKind>,
    },

    #[cfg(feature = "full")]
    #[error(transparent)]
    TomlEdit(#[from] TomlEditError),
}
