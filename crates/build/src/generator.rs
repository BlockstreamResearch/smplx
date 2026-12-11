use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde::Serialize;

use simplicityhl::TemplateAst;
use simplicityhl::UnstableFeatures;
use simplicityhl::resolution::DependencyMap;
use simplicityhl::resolution::ValidatedDeps;
use simplicityhl::source::CanonPath;
use simplicityhl::source::CanonSourceFile;

use smplx_sdk::target::TargetKind;

use crate::contract_id::ContractId;
use crate::macros::codegen::{
    TargetTokens, construct_program_name, convert_contract_name_to_contract_module,
    convert_contract_name_to_contract_source_const,
};
use crate::macros::parse::SimfContent;

use super::error::BuildError;

const METADATA_FILENAME: &str = "metadata.json";

pub struct ArtifactsGenerator {}

/// A single processed (flattened) `.simf` file with all metadata needed for binding generation.
///
/// Created once per source file and carries everything downstream — no recomputation
/// of paths or contract names in later stages.
struct SimfArtifact {
    /// Path relative to `base_dir` (e.g. `hash/func/sha256.simf`).
    /// Used to mirror the source structure under `out_dir/simf/`.
    relative_path: PathBuf,
    /// Full path to the file written under `out_dir/simf/`.
    /// Passed directly to `include_simf!` — no path reconstruction needed.
    mirrored_path: PathBuf,
    /// Contract name extracted from the `.simf` source file.
    contract_name: String,
}

#[derive(Default)]
struct TreeNode {
    files: Vec<SimfArtifact>,
    dirs: HashMap<String, TreeNode>,
}

#[derive(Default, Serialize)]
struct Metadata {
    target: TargetKind,
    sources: BTreeMap<String, SourceEntry>,
}

#[derive(Serialize)]
struct SourceEntry {
    cmr: ContractId,
    content: String,
}

impl ArtifactsGenerator {
    pub fn generate_artifacts(
        root_dir: &Path,
        out_dir: impl AsRef<Path>,
        base_dir: impl AsRef<Path>,
        simfs: &[impl AsRef<Path>],
        validated_deps: &ValidatedDeps,
        target: TargetKind,
    ) -> Result<(), BuildError> {
        let out_dir = out_dir.as_ref();
        let base_dir = base_dir.as_ref();

        let json_metadata_file = out_dir.join(METADATA_FILENAME);

        let pathdiff =
            pathdiff::diff_paths(base_dir, root_dir).ok_or_else(|| BuildError::FailedToFindCorrectRelativePath {
                root_dir: root_dir.to_path_buf(),
                simf_file: base_dir.to_path_buf(),
            })?;

        let simf_out_dir = out_dir.join(pathdiff);
        let mut metadata = Metadata {
            target,
            ..Metadata::default()
        };

        for simf in simfs {
            Self::check_module_names(simf.as_ref(), base_dir)?;
        }

        let artifacts = simfs
            .iter()
            .map(|s| {
                Self::process_simf(
                    s.as_ref(),
                    base_dir,
                    validated_deps,
                    &simf_out_dir,
                    target,
                    &mut metadata,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;

        let file = std::fs::File::create(&json_metadata_file)?;
        serde_json::to_writer_pretty(BufWriter::new(file), &metadata)?;

        let tree = Self::build_tree(artifacts)?;

        Self::generate_bindings(root_dir, out_dir, tree, target)?;

        Ok(())
    }

    pub fn build_dependency_map(
        validated_deps: &ValidatedDeps,
        entry_root_dir: impl AsRef<Path>,
    ) -> Result<DependencyMap, BuildError> {
        let canon_entry_root =
            CanonPath::canonicalize(entry_root_dir.as_ref()).map_err(BuildError::PathCanonicalization)?;

        validated_deps
            .with_root(canon_entry_root)
            .map_err(|e| BuildError::DependencyMap(e.to_string()))
    }

    /// Processes a single `.simf` source file into its metadata:
    /// - Writes its content to the mirrored path under `simf_out_dir`
    /// - Extracts the contract name
    ///
    /// All path and name information needed for downstream stages is captured
    /// here so later steps never need to re-derive anything.
    fn process_simf(
        source: &Path,
        base_dir: &Path,
        validated_deps: &ValidatedDeps,
        simf_out_dir: &Path,
        target: TargetKind,
        metadata: &mut Metadata,
    ) -> Result<SimfArtifact, BuildError> {
        let relative_path = source
            .strip_prefix(base_dir)
            .map_err(BuildError::NoBasePathForGeneration)?
            .to_path_buf();

        let mirrored_path = simf_out_dir.join(&relative_path);

        if let Some(parent) = mirrored_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let source_entry = Self::process_content(source, base_dir, validated_deps, target)?;
        fs::write(&mirrored_path, &source_entry.content)?;

        let relative_path_str = relative_path.display().to_string();
        metadata.sources.insert(relative_path_str, source_entry);

        let contract_name = SimfContent::extract_content_from_path(&source.to_path_buf())
            .map_err(BuildError::FailedToExtractContent)?
            .contract_name;

        Ok(SimfArtifact {
            relative_path,
            mirrored_path,
            contract_name,
        })
    }

    /// Reads and processes the content of a `.simf` file.
    fn process_content(
        source: &Path,
        project_root: &Path,
        validated_deps: &ValidatedDeps,
        target: TargetKind,
    ) -> Result<SourceEntry, BuildError> {
        let canon_source = CanonPath::canonicalize(source).map_err(BuildError::PathCanonicalization)?;
        let content = fs::read_to_string(source)?;
        let canon_source_file = CanonSourceFile::new(canon_source, Arc::from(content));
        let dependency_map = Self::build_dependency_map(validated_deps, project_root)?;

        let template = TemplateAst::new_with_dep(
            canon_source_file.clone(),
            &dependency_map,
            &UnstableFeatures::all(),
            target.jet_hinter(),
        )
        .map_err(|diags| BuildError::DryRun(diags.to_string()))?;
        let flattened = TemplateAst::flatten(canon_source_file, &dependency_map, &UnstableFeatures::all())
            .map_err(|diags| BuildError::Flattening(diags.to_string()))?;

        Ok(SourceEntry {
            cmr: ContractId::from_template(&template)?,
            content: flattened,
        })
    }

    /// Every directory between `base_dir` and `source` becomes a module of the bindings.
    fn check_module_names(source: &Path, base_dir: &Path) -> Result<(), BuildError> {
        let relative_path = source
            .strip_prefix(base_dir)
            .map_err(BuildError::NoBasePathForGeneration)?;

        for dir in relative_path.parent().into_iter().flat_map(Path::components) {
            let Component::Normal(name) = dir else {
                continue;
            };
            let name = name.to_string_lossy();

            if syn::parse_str::<syn::Ident>(&name).is_err() {
                return Err(BuildError::InvalidModuleName {
                    name: name.into_owned(),
                    path: source.to_path_buf(),
                });
            }
        }

        Ok(())
    }

    /// Arranges a flat list of artifacts into a tree mirroring the source directory layout.
    fn build_tree(artifacts: Vec<SimfArtifact>) -> Result<TreeNode, BuildError> {
        let mut root = TreeNode::default();

        for artifact in artifacts {
            let components: Vec<_> = artifact
                .relative_path
                .components()
                .filter_map(|c| {
                    if let Component::Normal(name) = c {
                        Some(name.to_string_lossy().into_owned())
                    } else {
                        None
                    }
                })
                .collect();

            // All components except the last are directories; the last is the file itself
            let mut current = &mut root;
            for dir in &components[..components.len().saturating_sub(1)] {
                current = current.dirs.entry(dir.clone()).or_default();
            }

            current.files.push(artifact);
        }

        Ok(root)
    }

    /// Recursively generates bindings for every node in the tree.
    fn generate_bindings(
        root_dir: &Path,
        out_dir: &Path,
        tree: TreeNode,
        target: TargetKind,
    ) -> Result<(), BuildError> {
        fs::create_dir_all(out_dir)?;

        let mut mod_names = Vec::new();

        for artifact in tree.files {
            let mod_name = Self::generate_simf_binding(root_dir, out_dir, artifact, target)?;
            mod_names.push(mod_name);
        }

        for (dir_name, subtree) in tree.dirs {
            Self::generate_bindings(root_dir, &out_dir.join(&dir_name), subtree, target)?;
            mod_names.push(dir_name);
        }

        Self::generate_mod_rs(out_dir, &mod_names)?;

        Ok(())
    }

    /// Generates a single `.rs` binding file for one simf artifact.
    fn generate_simf_binding(
        root_dir: &Path,
        out_dir: &Path,
        artifact: SimfArtifact,
        target: TargetKind,
    ) -> Result<String, BuildError> {
        let output_file = out_dir.join(format!("{}.rs", artifact.contract_name));

        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&output_file)?;

        let pathdiff = pathdiff::diff_paths(&artifact.mirrored_path, root_dir).ok_or_else(|| {
            BuildError::FailedToFindCorrectRelativePath {
                root_dir: root_dir.to_path_buf(),
                simf_file: artifact.mirrored_path.clone(),
            }
        })?;

        let code = Self::generate_simf_binding_code(&artifact.contract_name, &pathdiff, target)?;

        Self::expand_file(code, &mut file)?;

        Ok(artifact.contract_name)
    }

    fn generate_mod_rs(out_dir: impl AsRef<Path>, mod_names: &[String]) -> Result<(), BuildError> {
        let output_file = out_dir.as_ref().join("mod.rs");
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&output_file)?;

        let code = Self::generate_mod_binding_code(mod_names)?;

        Self::expand_file(code, &mut file)?;

        Ok(())
    }

    fn expand_file(code: TokenStream, buf: &mut dyn Write) -> Result<(), BuildError> {
        let file: syn::File = syn::parse2(code).map_err(|e| BuildError::GenerationFailed(e.to_string()))?;
        let prettystr = prettyplease::unparse(&file);

        buf.write_all(b"// This file is @generated by Simplex. Do not edit manually.\n\n")?;
        buf.write_all(prettystr.as_bytes())?;
        buf.flush()?;

        Ok(())
    }

    fn generate_simf_binding_code(
        contract_name: &str,
        target_simf: &Path,
        target: TargetKind,
    ) -> Result<TokenStream, BuildError> {
        let program_name = construct_program_name(contract_name);
        let include_simf_source_const = convert_contract_name_to_contract_source_const(contract_name);
        let include_simf_module = convert_contract_name_to_contract_module(contract_name);
        let target_simf_str = target_simf.to_string_lossy().into_owned();
        let target_str = target.to_string();
        let TargetTokens {
            module,
            network_type,
            script_type,
            ..
        } = TargetTokens::new(target);

        let code = quote! {
            use simplex::#module::{#network_type, Program, #script_type};
            use simplex::include_simf;
            use simplex::simplicityhl::simplicity::bitcoin::XOnlyPublicKey;
            use simplex::simplicityhl::Arguments;

            #[derive(Clone)]
            pub struct #program_name {
                program: Program,
            }

            impl #program_name {
                pub const SOURCE: &'static str = #include_simf_module::#include_simf_source_const;

                #[must_use]
                pub fn new(arguments: impl Into<Arguments>) -> Self {
                    Self {
                        program: Program::new(Self::SOURCE, arguments.into()),
                    }
                }

                #[must_use]
                pub fn with_taproot_pubkey(mut self, pub_key: XOnlyPublicKey) -> Self {
                    self.program = self.program.with_taproot_pubkey(pub_key);
                    self
                }

                #[must_use]
                pub fn with_storage_capacity(mut self, capacity: usize) -> Self {
                    self.program = self.program.with_storage_capacity(capacity);
                    self
                }

                // No #[must-use], as we don't return any value.
                pub fn set_storage_at(&mut self, index: usize, new_value: impl Into<Vec<u8>>) {
                    self.program.set_storage_at(index, new_value);
                }

                #[must_use]
                pub fn get_storage_len(&self) -> usize {
                    self.program.get_storage_len()
                }

                #[must_use]
                pub fn get_storage(&self) -> &[Vec<u8>] {
                    self.program.get_storage()
                }

                #[must_use]
                pub fn get_storage_at(&self, index: usize) -> Vec<u8> {
                    self.program.get_storage_at(index)
                }

                #[must_use]
                pub fn get_script_pubkey(&self, network: &#network_type) -> #script_type {
                    self.program.get_script_pubkey(network)
                }

                #[must_use]
                pub fn get_script_hash(&self, network: &#network_type) -> [u8; 32] {
                    self.program.get_script_hash(network)
                }

                #[must_use]
                pub fn get_cmr(&self) -> [u8; 32] {
                    self.program.get_cmr()
                }

                #[must_use]
                pub fn get_tapleaf_hash(&self) -> [u8; 32] {
                    self.program.get_tapleaf_hash()
                }
            }

            impl AsRef<Program> for #program_name {
                fn as_ref(&self) -> &Program {
                    &self.program
                }
            }

            impl AsMut<Program> for #program_name {
                fn as_mut(&mut self) -> &mut Program {
                    &mut self.program
                }
            }

            include_simf!(#target_simf_str, target = #target_str);
        };

        Ok(code)
    }

    fn generate_mod_binding_code(mod_names: &[String]) -> Result<TokenStream, BuildError> {
        let mod_idents = mod_names.iter().map(|x| format_ident!("{x}")).collect::<Vec<_>>();

        let code = quote! {
            #![allow(clippy::all)]
            #(
                #[rustfmt::skip]
                pub mod #mod_idents;
            )*
        };

        Ok(code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directories_must_be_rust_identifiers() {
        let base = Path::new("/project/simf");

        for valid in ["vault.simf", "vaults/vault.simf", "vaults/_2024/vault.simf"] {
            assert!(
                ArtifactsGenerator::check_module_names(&base.join(valid), base).is_ok(),
                "{valid}"
            );
        }
        for invalid in ["my-contracts/vault.simf", "2024/vault.simf", "mod/vault.simf"] {
            assert!(
                matches!(
                    ArtifactsGenerator::check_module_names(&base.join(invalid), base),
                    Err(BuildError::InvalidModuleName { .. })
                ),
                "{invalid}"
            );
        }
    }
}
