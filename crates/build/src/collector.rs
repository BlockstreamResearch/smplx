use std::collections::HashSet;
use std::fs;
use std::path::Path;

use simplicityhl::UnstableFeature;
use simplicityhl::UnstableFeatures;
use simplicityhl::resolution::DependencyMapBuilder;
use simplicityhl::source::CanonPath;

use smplx_sdk::target::TargetKind;

use crate::CONFIG_FILENAME;
use crate::config::LibConfig;
use crate::resolver::ResolvedDependencies;
use crate::{ArtifactsResolver, BuildConfig, DependencyConfig};

use super::error::BuildError;

/// A temporary context struct to hold global state during recursion.
/// This eliminates the need to pass `builder` and `visited`
/// into every single recursive call.
pub(crate) struct DepCollector {
    builder: DependencyMapBuilder,
    visited: HashSet<CanonPath>,
    /// The project's target, which every dependency must support.
    target: TargetKind,
    /// The unstable features of the project and of every dependency visited so far.
    unstable_features: Vec<UnstableFeature>,
}

impl DepCollector {
    /// A collector for a project on `target` that uses `unstable_features` itself.
    pub(crate) fn new(target: TargetKind, unstable_features: Vec<UnstableFeature>) -> Self {
        Self {
            builder: DependencyMapBuilder::new(),
            visited: HashSet::new(),
            target,
            unstable_features,
        }
    }

    pub(crate) fn collect(
        mut self,
        deps_config: &DependencyConfig,
        root: &CanonPath,
        root_simf_dir: &CanonPath,
        deps_dir: &Path,
    ) -> Result<ResolvedDependencies, BuildError> {
        self.visited.insert(root.clone());
        self.rec_collect(deps_config, root_simf_dir, root, deps_dir)?;

        let remappings = self
            .builder
            .validate_deps()
            .map_err(|e| BuildError::DependencyMap(e.to_string()))?;

        Ok(ResolvedDependencies {
            remappings,
            unstable_features: UnstableFeatures::new(self.unstable_features),
        })
    }

    /// Recursively registers each dependency's `simf` directory under its parent context,
    /// then recurses into the dependency's own config to discover transitive dependencies.
    ///
    /// # Example
    ///
    /// Given the dependency graph:
    /// ```text
    /// root -> A -> B
    /// root -> B
    /// ```
    ///
    /// Processing proceeds as follows:
    ///
    /// 1. Starting at `root`, register `A` as a dependency under `root`'s context,
    ///    then mark `root` as visited and recurse into `A`.
    /// 2. Inside `A`, register `B` as a dependency under `A`'s context, mark `A` as
    ///    visited, and recurse into `B`.
    /// 3. Inside `B`, `deps_config` is empty, so nothing is registered — recursion
    ///    simply returns.
    /// 4. Back at `root`, register `B` as a dependency under `root`'s context as well.
    ///    Note that the dependency is registered *before* checking `visited` — `root`
    ///    must record its own link to `B`, even though `B` itself was already visited
    ///    and does not need to be recursed into again.
    fn rec_collect(
        &mut self,
        deps_config: &DependencyConfig,
        simf_dir: &CanonPath,
        context: &CanonPath,
        deps_dir: &Path,
    ) -> Result<(), BuildError> {
        for (dep_name, dep) in &deps_config.inner {
            let loaded_context = ArtifactsResolver::resolve_dep_context(dep, context, deps_dir)?;

            let config_path = loaded_context.as_path().join(CONFIG_FILENAME);
            let config_source = fs::read_to_string(config_path)?;

            let lib = LibConfig::from_source(&config_source)?;
            if !lib.supports(self.target) {
                return Err(BuildError::TargetNotSupported {
                    dependency: dep_name.clone(),
                    target: self.target,
                    supported: lib.targets.unwrap_or_default(),
                });
            }

            let loaded_config = BuildConfig::from_source(&config_source)?;
            let loaded_simf_dir = CanonPath::canonicalize(&loaded_context.as_path().join(&loaded_config.src_dir))
                .map_err(BuildError::PathCanonicalization)?;

            // A dependency may only define import contexts inside its own package.
            if !loaded_simf_dir.starts_with(&loaded_context) {
                return Err(BuildError::DependencySourceOutsidePackage {
                    dep_name: dep_name.clone(),
                    package_root: loaded_context.as_path().to_path_buf(),
                    source_dir: loaded_simf_dir.as_path().to_path_buf(),
                });
            }

            self.builder
                .add_dependency(simf_dir.clone(), dep_name.clone(), loaded_simf_dir.clone());

            if !self.visited.insert(loaded_context.clone()) {
                continue;
            }

            self.unstable_features.extend(loaded_config.unstable_features);

            let nested_deps = DependencyConfig::from_source(&config_source)?;

            self.rec_collect(&nested_deps, &loaded_simf_dir, &loaded_context, deps_dir)?;
        }

        Ok(())
    }
}
