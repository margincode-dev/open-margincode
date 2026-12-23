//! Rules stated in `CLAUDE.md` that no other test notices being broken.

use crate::common::*;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    entries.map(|e| e.unwrap().path()).collect()
}

fn crates() -> Vec<PathBuf> {
    let mut dirs = files(&repo().join("crates"));
    dirs.retain(|dir| dir.join("Cargo.toml").is_file());
    dirs
}

#[tokio::test(flavor = "multi_thread")]
async fn every_route_but_healthz_and_ui_needs_the_token() {
    let e = env_with(|s| s.with_token(Some("sekrit".into()))).await;
    let mut refused = 0;
    for file in files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")) {
        for route in read(&file).split(".route(").skip(1) {
            let path = route.split('"').nth(1).unwrap();
            if ["/healthz", "/ui"].contains(&path) {
                continue;
            }
            // an open route answers 200, 400 or 405 here, whatever its method and parameters
            let uri = path.replace(['{', '}', '*'], "");
            let (status, body) = call(&e.app, "GET", &uri, None).await;
            assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}: {body}");
            refused += 1;
        }
    }
    assert!(refused > 50, "found only {refused} routes in src/");
}

#[test]
fn only_margincode_vcs_depends_on_jj_lib() {
    for dir in crates() {
        if !dir.ends_with("margincode-vcs") {
            let manifest = read(&dir.join("Cargo.toml"));
            assert!(!manifest.contains("jj-lib"), "{}", dir.display());
        }
    }
}

#[test]
fn jj_lib_is_pinned_to_one_version() {
    let manifest = read(&repo().join("crates/margincode-vcs/Cargo.toml"));
    assert!(manifest.contains("\njj-lib = \"="), "{manifest}");
}

#[test]
fn the_compose_project_keeps_its_name() {
    let compose = read(&repo().join("deploy/docker-compose.yml"));
    assert!(
        compose.lines().any(|line| line == "name: scholion"),
        "another project name starts existing stacks on empty volumes"
    );
}

#[test]
fn every_test_file_has_a_mod_line() {
    for dir in crates() {
        let main = dir.join("tests/main.rs");
        if !main.is_file() {
            continue;
        }
        let declared = read(&main);
        for file in files(&dir.join("tests")) {
            let name = file.file_name().unwrap().to_str().unwrap();
            let Some(module) = name.strip_suffix(".rs").filter(|m| *m != "main") else {
                continue;
            };
            let line = format!("mod {module};");
            assert!(
                declared.lines().any(|l| l == line),
                "{} never runs: tests/main.rs has no `{line}`",
                file.display()
            );
        }
    }
}
