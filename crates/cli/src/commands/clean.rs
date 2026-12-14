use std::path::Path;
use std::{fmt::Display, fs, path::PathBuf};

use smplx_build::config::DEFAULT_DEPENDENCY_DIR;
use smplx_build::{ArtifactsResolver, BuildConfig};

use crate::commands::CleanFlags;
use crate::commands::error::CleanError;
use crate::commands::error::CommandError;

pub struct Clean;

pub struct DeletedItems(Vec<PathBuf>);

impl Clean {
    /// Cleans up generated artifacts from the project.
    ///
    /// With `flags.remove_all`, also removes the repositories `simplex install` placed in
    /// [`DEFAULT_DEPENDENCY_DIR`], keeping anything else there, such as `path` libraries. The
    /// directory itself is removed once empty.
    ///
    /// # Errors
    /// Returns a `CommandError` if the artifacts directory cannot be resolved
    /// or if removing any directory fails.
    pub fn run(root_dir: &Path, config: &BuildConfig, flags: &CleanFlags) -> Result<(), CommandError> {
        let artifacts_dir = ArtifactsResolver::resolve_out_dir(root_dir, &config.out_dir, &config.src_dir)
            .map_err(|err| CleanError::ResolveOutDir(err.to_string()))?;

        let deps_dir = flags
            .remove_all
            .then(|| ArtifactsResolver::resolve_local_dir(root_dir, &DEFAULT_DEPENDENCY_DIR))
            .transpose()
            .map_err(|err| CleanError::ResolveOutDir(err.to_string()))?;

        let mut to_remove = vec![artifacts_dir];

        if let Some(dir) = &deps_dir {
            to_remove.extend(Self::installed_repos(dir)?);
        }

        let mut deleted = Self::delete_files(&to_remove)?;

        if let Some(dir) = deps_dir
            && Self::is_empty_dir(&dir)
        {
            fs::remove_dir(&dir).map_err(|e| CleanError::RemoveOutDir(e, dir.clone()))?;
            deleted.0.push(dir);
        }

        println!("Deleted files: {deleted}");

        Ok(())
    }

    /// Lists the repositories `simplex install` placed in `deps_dir`, by their hashed names.
    fn installed_repos(deps_dir: &Path) -> Result<Vec<PathBuf>, CleanError> {
        if !deps_dir.is_dir() {
            return Ok(Vec::new());
        }

        let entries = fs::read_dir(deps_dir).map_err(|e| CleanError::ReadDepsDir(e, deps_dir.to_path_buf()))?;
        let mut repos = Vec::new();

        for entry in entries {
            let entry = entry.map_err(|e| CleanError::ReadDepsDir(e, deps_dir.to_path_buf()))?;
            let path = entry.path();

            if path.is_dir() && ArtifactsResolver::is_hashed_repo_dir(&entry.file_name().to_string_lossy()) {
                repos.push(path);
            }
        }

        repos.sort();

        Ok(repos)
    }

    fn is_empty_dir(path: &Path) -> bool {
        fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
    }

    fn delete_files(paths: &[PathBuf]) -> Result<DeletedItems, CleanError> {
        let mut deleted = Vec::with_capacity(paths.len());

        for path in paths {
            if !path.exists() {
                continue;
            }

            fs::remove_dir_all(path).map_err(|e| CleanError::RemoveOutDir(e, path.clone()))?;
            deleted.push(path.clone());
        }

        Ok(DeletedItems(deleted))
    }
}

impl Display for DeletedItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::fmt::Write;

        let paths_len = self.0.len();
        let mut result = String::from("[");

        for (index, path) in self.0.iter().enumerate() {
            let _ = write!(result, "\n    {}", path.display());

            if index < paths_len - 1 {
                result.push(',');
            } else {
                result.push('\n');
            }
        }

        result.push(']');

        write!(f, "{result}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_all_keeps_path_libraries_in_deps() {
        let root = std::env::temp_dir().join(format!("smplx-clean-all-{}", std::process::id()));
        let deps_dir = root.join(DEFAULT_DEPENDENCY_DIR);
        let installed = deps_dir.join(
            ArtifactsResolver::generate_hashed_repo_path("https://github.com/org/my-lib.git", None, None).unwrap(),
        );
        let library = deps_dir.join("merkle");

        fs::create_dir_all(&installed).unwrap();
        fs::create_dir_all(&library).unwrap();

        let flags = CleanFlags { remove_all: true };
        let result = Clean::run(&root, &BuildConfig::default(), &flags);
        let (installed_left, library_left) = (installed.exists(), library.exists());

        fs::remove_dir_all(&library).unwrap();
        Clean::run(&root, &BuildConfig::default(), &flags).unwrap();
        let deps_dir_left = deps_dir.exists();
        fs::remove_dir_all(&root).unwrap();

        result.unwrap();
        assert!(!installed_left);
        assert!(library_left);
        assert!(!deps_dir_left);
    }
}
