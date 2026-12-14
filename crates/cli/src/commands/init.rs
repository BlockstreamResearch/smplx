use std::{fs, fs::OpenOptions, io::Write, path::Path};

use smplx_sdk::target::TargetKind;

use crate::commands::error::CommandError;
use crate::commands::error::InitError;
use crate::config::INIT_CONFIG;

pub const SIMPLEX_CRATE_NAME: &str = "smplx-std";

const MANIFEST_PATH: &str = "Cargo.toml";
const LIB_RS_PATH: &str = "src/lib.rs";
const TEST_RS_PATH: &str = "tests/p2pk_test.rs";
const P2PK_SIMF_PATH: &str = "simf/p2pk.simf";
const GITIGNORE_PATH: &str = ".gitignore";
const GITIGNORE_ENTRIES: [&str; 4] = ["target/", "src/artifacts", "fuzz-failures/", "deps/"];

pub struct Init;

impl Init {
    /// Initializes a new Simplex project at the specified configuration path.
    ///
    /// This method generates the necessary project files and directories (including
    /// `Cargo.toml`, source files, test templates, and configuration files) in place.
    /// With a `target`, `Simplex.toml` sets `[project] target`. Without one, the project keeps the
    /// default, Elements.
    ///
    /// # Errors
    /// Returns a `CommandError` if a file to generate already exists, or if creating directories,
    /// writing project files, or fetching the latest crate version from `crates.io` fails.
    pub fn run(smplx_conf_path: impl AsRef<Path>, target: Option<TargetKind>) -> Result<(), CommandError> {
        Self::check_files_absent(smplx_conf_path.as_ref())?;
        Self::generate_lib_inplace(&smplx_conf_path, target.unwrap_or_default())?;

        Self::fill_simplex_toml(smplx_conf_path, target)?;

        Ok(())
    }

    /// Checks that none of the files to generate exists, so nothing is overwritten. An existing
    /// `.gitignore` gets the missing entries appended instead.
    fn check_files_absent(config_path: &Path) -> Result<(), InitError> {
        let pwd = config_path
            .parent()
            .ok_or_else(|| InitError::ResolveParent(config_path.to_path_buf()))?;

        let existing = [MANIFEST_PATH, LIB_RS_PATH, TEST_RS_PATH, P2PK_SIMF_PATH]
            .into_iter()
            .map(|path| pwd.join(path))
            .chain(std::iter::once(config_path.to_path_buf()))
            .find(|path| path.exists());

        match existing {
            Some(path) => Err(InitError::FileExists(path)),
            None => Ok(()),
        }
    }

    fn fill_simplex_toml(config_path: impl AsRef<Path>, target: Option<TargetKind>) -> Result<(), InitError> {
        let path_to_write = config_path.as_ref();
        Self::write_to_file(path_to_write, Self::config_content(target))?;

        println!("Config written to: '{}'", path_to_write.display());

        Ok(())
    }

    /// The default config, with `[project] target` set when a `target` is given.
    fn config_content(target: Option<TargetKind>) -> String {
        let Some(target) = target else {
            return INIT_CONFIG.to_string();
        };

        INIT_CONFIG.replacen(
            "# [project]\n# target = \"elements\"",
            &format!("[project]\ntarget = \"{target}\""),
            1,
        )
    }

    fn generate_lib_inplace(config_path: impl AsRef<Path>, target: TargetKind) -> Result<(), InitError> {
        let pwd = config_path.as_ref().parent().unwrap();
        let name = Self::get_project_name(pwd)?;

        // Create `Cargo.toml` file
        let manifest = {
            let mut manifest = toml_edit::DocumentMut::new();
            manifest["package"] = toml_edit::Item::Table(toml_edit::Table::new());
            manifest["package"]["name"] = toml_edit::value(name);
            manifest["package"]["version"] = toml_edit::value("0.1.0");
            manifest["package"]["edition"] = toml_edit::value("2024");

            // Tests spend most of their time in the dependencies. Optimize them even in dev builds
            let profile = "\n[profile.dev.package.\"*\"]\nopt-level = 3\n"
                .parse::<toml_edit::DocumentMut>()
                .expect("the profile is valid TOML");
            manifest["profile"] = profile["profile"].clone();

            let mut dep_table = toml_edit::Table::default();
            dep_table.insert(
                SIMPLEX_CRATE_NAME,
                toml_edit::Item::Value(toml_edit::Value::String(toml_edit::Formatted::new(
                    Self::get_smplx_max_version()?,
                ))),
            );

            manifest["dependencies"] = toml_edit::Item::Table(dep_table);

            manifest
        };

        let default_lib_rs_file_content: &[u8] = { b"pub mod artifacts;" };
        let default_test_file_content = format!(
            "\
use simplex::{target}::TestContext;

/// For a complete working example, browse the source at:
/// <https://github.com/BlockstreamResearch/smplx/blob/master/examples/{target}/tests/basic_test.rs>
#[simplex::test]
fn dummy_test(context: TestContext) {{
    // your test code here
    todo!()
}}"
        );
        let default_p2pk_simf_file_content: &[u8] = {
            b"\
fn main() {
    jet::bip_0340_verify((param::PUBLIC_KEY, jet::sig_all_hash()), witness::SIGNATURE)
}"
        };

        let manifest_path = pwd.join(MANIFEST_PATH);
        let lib_rs_path = pwd.join(LIB_RS_PATH);
        let p2pk_simf_content = pwd.join(P2PK_SIMF_PATH);
        let test_rs_path = pwd.join(TEST_RS_PATH);
        let gitignore_path = pwd.join(GITIGNORE_PATH);

        Self::write_to_file(manifest_path, manifest.to_string())?;
        Self::write_to_file(&lib_rs_path, default_lib_rs_file_content)?;
        Self::write_to_file(&test_rs_path, default_test_file_content)?;
        Self::write_to_file(&p2pk_simf_content, default_p2pk_simf_file_content)?;
        Self::update_gitignore(&gitignore_path)?;

        Self::execute_cargo_fmt(lib_rs_path)?;

        Ok(())
    }

    fn get_project_name(path: &Path) -> Result<String, InitError> {
        let file_name = path
            .file_name()
            .ok_or_else(|| InitError::PackageName(path.to_path_buf()))?;

        let file_name = file_name
            .to_str()
            .ok_or_else(|| InitError::NonUnicodeName(format!("{}", file_name.display())))?;

        Ok(format!("simplex_{file_name}"))
    }

    fn get_smplx_max_version() -> Result<String, InitError> {
        let url = format!("https://crates.io/api/v1/crates/{SIMPLEX_CRATE_NAME}");

        let body = ureq::get(&url)
            .header("User-Agent", "simplex_generator")
            .call()
            .map_err(|e| InitError::CratesIoFetch(format!("Failed to fetch crate info: {e}")))?
            .body_mut()
            .read_to_string()
            .map_err(|e| InitError::CratesIoFetch(format!("Invalid response body: {e}")))?;

        let json: serde_json::Value =
            serde_json::from_str(&body).map_err(|e| InitError::CratesIoFetch(format!("Failed to parse JSON: {e}")))?;

        let latest_version = json["crate"]["max_stable_version"]
            .as_str()
            .ok_or_else(|| InitError::CratesIoFetch("Could not find max_version in response".to_string()))?;

        Ok(latest_version.to_string())
    }

    fn write_to_file(path: impl AsRef<Path>, content: impl AsRef<[u8]>) -> Result<(), InitError> {
        let path = path.as_ref();

        fs::create_dir_all(
            path.parent()
                .ok_or_else(|| InitError::ResolveParent(path.to_path_buf()))?,
        )
        .map_err(|e| InitError::CreateDirs(e, path.to_path_buf()))?;

        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .map_err(|e| InitError::OpenFile(e, path.to_path_buf()))?;
        file.write_all(content.as_ref())
            .map_err(|e| InitError::WriteToFile(e, path.to_path_buf()))?;
        file.flush()
            .map_err(|e| InitError::WriteToFile(e, path.to_path_buf()))?;

        Ok(())
    }

    /// Appends the entries `.gitignore` doesn't have yet, creating the file if needed.
    fn update_gitignore(path: &Path) -> Result<(), InitError> {
        let mut content = match fs::read_to_string(path) {
            Ok(content) => content,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(InitError::OpenFile(err, path.to_path_buf())),
        };

        let missing: Vec<&str> = GITIGNORE_ENTRIES
            .into_iter()
            .filter(|entry| !content.lines().any(|line| line.trim() == *entry))
            .collect();

        if missing.is_empty() {
            return Ok(());
        }

        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }

        for entry in missing {
            content.push_str(entry);
            content.push('\n');
        }

        fs::write(path, content).map_err(|e| InitError::WriteToFile(e, path.to_path_buf()))
    }

    #[allow(clippy::unnecessary_wraps)]
    fn execute_cargo_fmt(file: impl AsRef<Path>) -> Result<(), InitError> {
        let mut cargo_test_command = std::process::Command::new("rustfmt");

        cargo_test_command
            .args(["--config", "skip_children=true"])
            .arg(file.as_ref());

        let _output = cargo_test_command.output().map_err(InitError::FmtError);

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::config::CONFIG_FILENAME;

    use super::*;

    #[test]
    fn config_sets_the_given_target() {
        let config: toml::Table = toml::from_str(&Init::config_content(Some(TargetKind::Bitcoin))).unwrap();

        assert_eq!(config["project"]["target"].as_str(), Some("bitcoin"));
        assert!(
            toml::from_str::<toml::Table>(&Init::config_content(None))
                .unwrap()
                .get("project")
                .is_none()
        );
    }

    #[test]
    fn existing_project_files_are_not_overwritten() {
        let dir = std::env::temp_dir().join(format!("smplx-init-existing-{}", std::process::id()));
        let manifest = dir.join(MANIFEST_PATH);

        fs::create_dir_all(&dir).unwrap();
        fs::write(&manifest, "[package]").unwrap();

        let result = Init::run(dir.join(CONFIG_FILENAME), None);
        let content = fs::read_to_string(&manifest).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert!(matches!(
            result,
            Err(CommandError::Init(InitError::FileExists(path))) if path == manifest
        ));
        assert_eq!(content, "[package]");
    }

    #[test]
    fn missing_gitignore_entries_are_appended() {
        let path = std::env::temp_dir().join(format!("smplx-init-gitignore-{}", std::process::id()));

        fs::write(&path, "target/\ndeps/").unwrap();
        Init::update_gitignore(&path).unwrap();
        let content = fs::read_to_string(&path).unwrap();
        fs::remove_file(&path).unwrap();

        assert_eq!(content, "target/\ndeps/\nsrc/artifacts\nfuzz-failures/\n");
    }

    #[test]
    fn rustfmt_accepts_an_absolute_source_path() {
        let path = std::env::temp_dir().join(format!("smplx-valid-{}.rs", std::process::id()));

        fs::write(&path, "fn main(){}").unwrap();
        Init::execute_cargo_fmt(&path).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "fn main() {}\n");

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn rustfmt_accepts_the_initial_unresolved_artifacts_module() {
        let path = std::env::temp_dir().join(format!("smplx-initial-lib-{}.rs", std::process::id()));

        fs::write(&path, "pub mod artifacts;").unwrap();
        Init::execute_cargo_fmt(&path).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "pub mod artifacts;\n");

        fs::remove_file(path).unwrap();
    }
}
