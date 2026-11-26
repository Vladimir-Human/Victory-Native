use std::path::Path;
use std::process::{Command, Output};

fn config(temp: &Path, paths: &[(&str, &Path)]) -> Output {
    let file = temp.join("victory.toml");
    std::fs::write(&file, "[paths]\n").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_victory"));
    command
        .arg("config")
        .current_dir(temp)
        .env("VICTORY_CONFIG", &file)
        .env_remove("VICTORY_GAME_DIR")
        .env_remove("VICTORY_TEST_TITLES")
        .env("VICTORY_CACHE_DIR", temp.join("cache"))
        .env("VICTORY_DATA_DIR", temp.join("data"));
    for (name, path) in paths {
        command.env(name, path);
    }
    command.output().unwrap()
}

#[test]
fn config_accepts_external_paths_that_do_not_exist_yet() {
    let temp = tempfile::tempdir().unwrap();
    let output = config(temp.path(), &[]);
    assert!(output.status.success(), "{output:?}");
    assert!(!String::from_utf8_lossy(&output.stdout).contains("POLICY VIOLATION"));
    assert!(!temp.path().join("cache").exists());
    assert!(!temp.path().join("data").exists());
}

#[test]
fn config_fails_for_each_path_inside_the_source_tree() {
    let temp = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in [
        "VICTORY_GAME_DIR",
        "VICTORY_TEST_TITLES",
        "VICTORY_CACHE_DIR",
        "VICTORY_DATA_DIR",
    ] {
        let path = root.join("not-created-by-config");
        let output = config(temp.path(), &[(name, &path)]);
        assert!(!output.status.success(), "{name} was accepted: {output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("POLICY VIOLATION"));
    }
}

#[test]
fn config_reports_all_violations_in_another_source_tree() {
    let temp = tempfile::tempdir().unwrap();
    let other = temp.path().join("other-source-tree");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join(".victory-root"), "").unwrap();
    let output = config(
        temp.path(),
        &[
            ("VICTORY_CACHE_DIR", &other.join("cache")),
            ("VICTORY_DATA_DIR", &other.join("data")),
        ],
    );
    assert!(!output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.matches("POLICY VIOLATION").count(), 2, "{stdout}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("2 configured path(s) violate the asset policy"),
        "{stderr}"
    );
}
