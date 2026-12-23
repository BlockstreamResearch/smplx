#[cfg(feature = "full")]
use std::collections::BTreeSet;
use std::fs;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Component, Path, PathBuf};

#[cfg(feature = "full")]
use globwalk::FileType;

use simplicityhl::UnstableFeatures;
#[cfg(feature = "full")]
use simplicityhl::parse::{self, ParseFromStr};
use simplicityhl::resolution::ValidatedDeps;
use simplicityhl::source::CanonPath;
#[cfg(feature = "full")]
use simplicityhl::str::FunctionName;

use smplx_sdk::target::TargetKind;

use crate::collector::DepCollector;
use crate::config::{DEFAULT_DEPENDENCY_DIR, Dependency, GitRef};
use crate::{BuildConfig, CONFIG_FILENAME, DependencyConfig};

use super::error::BuildError;

const BASE58_ALPHABET: &[u8; 58] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// Base58 digits needed for any `u64`.
const BASE58_U64_LEN: usize = 11;

pub struct ArtifactsResolver {}

/// A project's dependency tree, resolved for one target.
pub struct ResolvedDependencies {
    /// The import remappings of the project and every dependency.
    pub remappings: ValidatedDeps,
    /// The unstable features of the project and every dependency.
    pub unstable_features: UnstableFeatures,
}

impl ArtifactsResolver {
    #[cfg(feature = "full")]
    pub fn resolve_files_to_build(
        root_dir: &Path,
        src_dir: &impl AsRef<str>,
        simfs: &[impl AsRef<str>],
    ) -> Result<Vec<PathBuf>, BuildError> {
        let files = Self::resolve_simf_files(root_dir, src_dir, simfs)?;

        let mut paths = Vec::new();

        for path in files {
            let content = std::fs::read_to_string(&path)?;

            match parse::Program::parse_from_str(&content) {
                Ok(program) if Self::rec_main_checker(program.items(), &FunctionName::main()) => paths.push(path),
                Ok(_) => {}
                Err(error) => {
                    return Err(BuildError::SourceParse {
                        path,
                        error: error.to_string(),
                    });
                }
            }
        }

        Ok(paths)
    }

    /// Resolves every source file matched by `simfs` beneath `src_dir` relative
    /// to `project_root`.
    ///
    /// Returned paths are canonicalized, sorted, and deduplicated. Unlike
    /// [`Self::resolve_files_to_build`], this does not require a source file to
    /// contain a `main` function.
    ///
    /// # Errors
    /// Returns a [`BuildError`] if a glob cannot be constructed or a matching
    /// path cannot be canonicalized.
    #[cfg(feature = "full")]
    pub fn resolve_simf_files(
        project_root: impl AsRef<Path>,
        src_dir: impl AsRef<str>,
        simfs: &[impl AsRef<str>],
    ) -> Result<BTreeSet<PathBuf>, BuildError> {
        let base = project_root.as_ref().join(src_dir.as_ref());
        let walker = globwalk::GlobWalkerBuilder::from_patterns(base, simfs)
            .follow_links(true)
            .file_type(FileType::FILE)
            .build()?
            .filter_map(Result::ok);
        let mut paths = BTreeSet::new();

        for entry in walker {
            paths.insert(entry.path().to_path_buf().canonicalize()?);
        }

        Ok(paths)
    }

    /// The directory `path` names, relative to `root_dir` unless absolute.
    ///
    /// The directory may not exist yet, so the path isn't canonicalized.
    ///
    /// # Errors
    /// Returns `BuildError::GenerationPath` if the path has an extension or is a file.
    pub fn resolve_local_dir(root_dir: &Path, path: &impl AsRef<Path>) -> Result<PathBuf, BuildError> {
        // `join` keeps `path` as is when it is already absolute
        let dir = root_dir.join(path);

        if dir.extension().is_some() {
            return Err(BuildError::GenerationPath(format!(
                "Directories can't have an extension, path: '{}'",
                dir.display()
            )));
        }

        if dir.is_file() {
            return Err(BuildError::GenerationPath(format!(
                "'{}' is a file, not a directory",
                dir.display()
            )));
        }

        Ok(dir)
    }

    /// Resolves `out_dir` like [`Self::resolve_local_dir`], refusing one that overlaps the project or
    /// its sources.
    pub fn resolve_out_dir(
        root_dir: &Path,
        out_dir: &impl AsRef<Path>,
        src_dir: &impl AsRef<Path>,
    ) -> Result<PathBuf, BuildError> {
        let resolved = Self::resolve_local_dir(root_dir, out_dir)?;

        let out = Self::normalize(&resolved);
        let root = Self::normalize(root_dir);
        let src = Self::normalize(&root_dir.join(src_dir));

        if root.starts_with(&out) || src.starts_with(&out) || out.starts_with(&src) {
            return Err(BuildError::OutDirOverlapsSources(resolved));
        }

        Ok(resolved)
    }

    /// Recursively walks the dependency tree of the project at `root_dir` and resolves every package.
    ///
    /// Each dependency may have its own config file declaring further dependencies.
    /// Those are registered under the declaring package's `src_dir`, so each package's imports,
    /// `crate::` included, resolve against its own `src_dir`.
    /// Every dependency must support `target`.
    pub fn resolve_dependencies(
        root_dir: &Path,
        deps_config: &DependencyConfig,
        target: TargetKind,
    ) -> Result<ResolvedDependencies, BuildError> {
        let canon_root = CanonPath::canonicalize(root_dir).map_err(BuildError::PathCanonicalization)?;

        let config_source = fs::read_to_string(canon_root.as_path().join(CONFIG_FILENAME))?;
        let root_config = BuildConfig::from_source(&config_source)?;
        let root_simf_dir = CanonPath::canonicalize(&canon_root.as_path().join(&root_config.src_dir))
            .map_err(BuildError::PathCanonicalization)?;

        // Flat install dir shared by every git dependency at any nesting depth,
        // mirroring `install`. Left un-canonicalized so pure-path projects
        // (which never create `deps/`) don't fail here.
        let deps_dir = canon_root.as_path().join(DEFAULT_DEPENDENCY_DIR);

        DepCollector::new(target, root_config.unstable_features).collect(
            deps_config,
            &canon_root,
            &root_simf_dir,
            &deps_dir,
        )
    }

    /// Resolves the on-disk package root for a single dependency.
    ///
    /// - `path` dependencies resolve relative to the parent package (`context`).
    /// - `git` dependencies resolve into the flat install dir (`deps_dir`), using the same
    ///   hashed directory name `install` creates. `deps` dir is unused for `path` dependencies.
    pub fn resolve_dep_context(
        dep: &Dependency,
        context: &CanonPath,
        deps_dir: &Path,
    ) -> Result<CanonPath, BuildError> {
        let raw_path = match dep {
            Dependency::Path(path) => context.as_path().join(path),
            Dependency::Git {
                url,
                reference,
                package,
            } => {
                let hashed = ArtifactsResolver::generate_hashed_repo_path(url, reference.as_ref(), package.as_deref())
                    .ok_or_else(|| BuildError::InvalidGitUrl(Dependency::redact_credentials(url)))?;
                deps_dir.join(hashed)
            }
        };

        CanonPath::canonicalize(&raw_path).map_err(BuildError::PathCanonicalization)
    }

    /// Converts "https://github.com/smplx/core.git"
    /// into a Cargo-style path: "core-5HueCGU8rMj" (11 base58 characters)
    ///
    /// # Returns
    ///
    /// - `Some(PathBuf)` when a repository name can be extracted from the URL.
    /// - `None` when the URL has no repository path.
    ///
    /// A trailing `/` is ignored.
    pub fn generate_hashed_repo_path(url: &str, reference: Option<&GitRef>, package: Option<&str>) -> Option<PathBuf> {
        let repo_name = Self::repo_name(url)?;
        let url = url.trim_end_matches('/');

        // Only fields that are actually set take part in the key, so adding a new
        // optional field never changes the directory of dependencies that don't set the field.
        let reference = reference.map(|reference| match reference {
            GitRef::Rev(rev) => format!("rev={rev}"),
            GitRef::Tag(tag) => format!("tag={tag}"),
            GitRef::Branch(branch) => format!("branch={branch}"),
        });
        let package = package.map(|package| format!("package={package}"));

        let key = std::iter::once(url.to_owned())
            .chain(reference)
            .chain(package)
            .collect::<Vec<_>>();

        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        let hash_value = hasher.finish();

        let dir_name = format!("{}-{}", repo_name, Self::encode_base58(hash_value));

        Some(PathBuf::from(dir_name))
    }

    /// Tells whether `dir_name` has the `<repo>-<hash>` form of [`Self::generate_hashed_repo_path`].
    #[must_use]
    pub fn is_hashed_repo_dir(dir_name: &str) -> bool {
        dir_name.rsplit_once('-').is_some_and(|(repo_name, hash)| {
            !repo_name.is_empty()
                && hash.len() == BASE58_U64_LEN
                && hash.bytes().all(|byte| BASE58_ALPHABET.contains(&byte))
        })
    }

    /// The last segment of the path in `url`, without `.git`. `None` when the URL has no repository path.
    pub(crate) fn repo_name(url: &str) -> Option<&str> {
        let path = match url.split_once("://") {
            Some((_, rest)) => rest.split_once('/')?.1,
            None => url,
        };
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);

        path.split('/').next_back().filter(|name| !name.is_empty())
    }

    /// Resolves `.` and `..` without touching the filesystem, as `path` may not exist yet.
    pub(crate) fn normalize(path: &Path) -> PathBuf {
        let mut normalized = PathBuf::new();

        for component in path.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    normalized.pop();
                }
                other => normalized.push(other),
            }
        }

        normalized
    }

    /// Encodes `value` in base58, left-padded to a fixed [`BASE58_U64_LEN`] characters.
    fn encode_base58(mut value: u64) -> String {
        let mut digits = [BASE58_ALPHABET[0]; BASE58_U64_LEN];

        for digit in digits.iter_mut().rev() {
            *digit = BASE58_ALPHABET[(value % 58) as usize];
            value /= 58;
        }

        digits.iter().map(|&digit| char::from(digit)).collect()
    }

    #[cfg(feature = "full")]
    /// Recursively searches `items` (descending into nested modules) for a
    /// function named `main`, finding it even when nested inside `mod { ... }` blocks.
    fn rec_main_checker(items: &[parse::Item], main_name: &FunctionName) -> bool {
        items.iter().any(|item| match item {
            parse::Item::Function(func) => func.name() == main_name,
            parse::Item::Module(module) => Self::rec_main_checker(module.items(), main_name),
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use simplicityhl::UnstableFeature;

    use super::*;

    #[test]
    fn hashed_repo_dirs_are_recognized() {
        let dir =
            ArtifactsResolver::generate_hashed_repo_path("https://github.com/org/my-lib.git", None, None).unwrap();

        assert!(ArtifactsResolver::is_hashed_repo_dir(dir.to_str().unwrap()));

        for name in ["merkle", "my-lib", "-11111111111", "my-lib-0OIl1111111"] {
            assert!(!ArtifactsResolver::is_hashed_repo_dir(name), "{name}");
        }
    }

    #[test]
    fn trailing_slash_does_not_change_the_repo_dir() {
        for url in ["https://github.com/org/my-lib", "https://github.com/org/my-lib.git"] {
            let dir = ArtifactsResolver::generate_hashed_repo_path(url, None, None).unwrap();

            assert!(dir.to_str().unwrap().starts_with("my-lib-"), "{}", dir.display());

            for slashes in ["/", "//"] {
                let url = format!("{url}{slashes}");

                assert_eq!(
                    ArtifactsResolver::generate_hashed_repo_path(&url, None, None).as_ref(),
                    Some(&dir),
                    "{url}"
                );
            }
        }

        for url in [
            "",
            "/",
            "https://",
            "https://github.com",
            "https://github.com//",
            "https://github.com/org/.git",
        ] {
            assert!(
                ArtifactsResolver::generate_hashed_repo_path(url, None, None).is_none(),
                "{url}"
            );
        }
    }

    #[test]
    fn out_dir_cannot_hold_the_project_or_overlap_its_sources() {
        let root = Path::new("/project");

        assert!(ArtifactsResolver::resolve_out_dir(root, &"src/artifacts", &"simf").is_ok());

        for out_dir in ["", ".", "..", "simf", "./simf/../simf", "/"] {
            assert!(
                ArtifactsResolver::resolve_out_dir(root, &out_dir, &"simf").is_err(),
                "{out_dir}"
            );
        }
        assert!(ArtifactsResolver::resolve_out_dir(root, &"contracts", &"contracts/simf").is_err());
        assert!(ArtifactsResolver::resolve_out_dir(root, &"src/artifacts", &"src").is_err());
        assert!(ArtifactsResolver::resolve_out_dir(root, &"src/artifacts", &".").is_err());
    }

    #[test]
    fn unstable_features_include_nested_dependencies() {
        let root = std::env::temp_dir().join(format!("smplx-unstable-features-{}", std::process::id()));
        let packages = [
            (
                "",
                "[build]\nunstable_features = [\"imports\"]\n[dependencies]\nlib = { path = \"lib\" }",
            ),
            ("lib", "[dependencies]\nnested = { path = \"../nested\" }"),
            ("nested", "[build]\nunstable_features = [\"enums\", \"imports\"]"),
        ];

        for (dir, config) in packages {
            fs::create_dir_all(root.join(dir).join("simf")).unwrap();
            fs::write(root.join(dir).join(CONFIG_FILENAME), config).unwrap();
        }

        let deps = DependencyConfig::from_source(packages[0].1).unwrap();
        let resolved = ArtifactsResolver::resolve_dependencies(&root, &deps, TargetKind::Elements);
        fs::remove_dir_all(&root).unwrap();

        assert_eq!(
            resolved.unwrap().unstable_features,
            UnstableFeatures::new([UnstableFeature::Imports, UnstableFeature::Enums])
        );
    }
}
