use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn simplex(work: &Path, home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_simplex"));
    command
        .arg("skill")
        .current_dir(work)
        .env("SIMPLEX_DIR", home)
        .env_remove("XDG_CONFIG_HOME");
    command
}

fn skill_path(command: &mut Command) -> PathBuf {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1, "stdout must contain only the path");
    let path = PathBuf::from(stdout.trim_end());
    assert!(path.is_absolute());
    assert!(path.join("SKILL.md").is_file());
    path
}

fn assert_bundle(extracted: &Path) {
    let expected = [
        "SKILL.md",
        "references/audit.md",
        "references/language.md",
        "references/provenance.md",
        "references/simplex.md",
        "references/testing.md",
        "references/timelocks.md",
    ];
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
    for relative in expected {
        assert_eq!(
            fs::read(source.join(relative)).unwrap(),
            fs::read(extracted.join(relative)).unwrap()
        );
    }
    let mut actual = Vec::new();
    collect_paths(extracted, extracted, &mut actual);
    actual.sort();
    assert_eq!(actual, expected.map(PathBuf::from));
}

fn collect_paths(root: &Path, dir: &Path, paths: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            collect_paths(root, &entry.path(), paths);
        } else {
            paths.push(entry.path().strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

#[test]
fn relocated_binary_extracts_only_packaged_resources_without_a_project() {
    let temp = tempfile::tempdir().unwrap();
    let binary = temp.path().join("simplex");
    fs::copy(env!("CARGO_BIN_EXE_simplex"), &binary).unwrap();
    let home = temp.path().join("installation with spaces");
    let mut command = Command::new(binary);
    command.arg("skill").current_dir(temp.path()).env("SIMPLEX_DIR", &home);
    let path = skill_path(&mut command);
    assert!(path.starts_with(home.canonicalize().unwrap()));
    assert_bundle(&path);

    assert_eq!(path, skill_path(&mut simplex(temp.path(), &home)));
}

#[test]
fn simultaneous_calls_publish_one_complete_bundle() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("installation");
    let handles = (0..4)
        .map(|_| {
            let work = temp.path().to_path_buf();
            let home = home.clone();
            std::thread::spawn(move || skill_path(&mut simplex(&work, &home)))
        })
        .collect::<Vec<_>>();
    let paths = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect::<Vec<_>>();
    assert!(paths.iter().all(|path| path == &paths[0]));
    assert_bundle(&paths[0]);
    assert_eq!(fs::read_dir(home.join("skills")).unwrap().count(), 1);
}

#[test]
fn modified_resources_fail_without_overwriting_local_content() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("installation");
    let path = skill_path(&mut simplex(temp.path(), &home));
    let resource = path.join("references/testing.md");
    fs::write(&resource, "local changes").unwrap();
    let output = simplex(temp.path(), &home).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing or modified"));
    assert_eq!(fs::read_to_string(resource).unwrap(), "local changes");
}

#[test]
fn extraction_error_does_not_print_a_path() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("not-a-directory");
    fs::write(&home, "keep").unwrap();
    let output = simplex(temp.path(), &home).output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}

#[test]
fn installer_environment_fallbacks_and_relative_override_return_absolute_paths() {
    let temp = tempfile::tempdir().unwrap();
    let mut command = simplex(temp.path(), temp.path());
    command.env_remove("SIMPLEX_DIR").env("HOME", temp.path());
    let home_path = skill_path(&mut command);
    assert!(home_path.starts_with(temp.path().join(".simplex").canonicalize().unwrap()));

    let xdg = temp.path().join("config");
    command.env("XDG_CONFIG_HOME", &xdg);
    let xdg_path = skill_path(&mut command);
    assert!(xdg_path.starts_with(xdg.join(".simplex").canonicalize().unwrap()));

    command.env("SIMPLEX_DIR", "relative-installation");
    let relative_path = skill_path(&mut command);
    assert!(relative_path.starts_with(temp.path().join("relative-installation").canonicalize().unwrap()));

    command
        .env_remove("SIMPLEX_DIR")
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME");
    let output = command.output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn skill_accepts_no_operands_and_describes_its_output() {
    use clap::Parser;
    use smplx_cli::Cli;

    assert!(Cli::try_parse_from(["simplex", "skill"]).is_ok());

    let help = Cli::try_parse_from(["simplex", "skill", "--help"]).unwrap_err();
    assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
    assert!(help.to_string().contains("absolute directory"));
}
