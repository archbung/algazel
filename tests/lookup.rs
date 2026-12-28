use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
use tempfile::TempDir;

fn git(repo: &Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    let result = cmd
        .current_dir(repo)
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
}

fn repo() -> TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    git(root, &["init", "-q"]);
    fs::write(
        root.join("notes [1].md"),
        "first\nEvidence α\nEvidence β\nlast",
    )
    .unwrap();
    fs::write(root.join("binary"), b"hidden\0text").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "Original"]);
    tmp
}

fn command(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_agz"))
        .arg("--repo")
        .arg(root)
        .arg("--json")
        .args(args)
        .output()
        .unwrap()
}

fn success(root: &Path, args: &[&str]) -> Value {
    let r = command(root, args);
    assert!(r.status.success(), "{r:?}");
    serde_json::from_slice(&r.stdout).unwrap()
}

#[test]
fn locator_survives_edits_and_commits() {
    let tmp = repo();
    let root = tmp.path();
    fs::write(root.join("notes [1].md"), "new evidence\n").unwrap();
    let first = success(root, &["search", "Evidence", "notes [1].md", "-k", "1"]);
    assert_eq!(first["truncated"], true);
    let hit = &first["results"][0];
    assert_eq!(hit["line"], 2);
    assert_eq!(hit["text"], "Evidence α");
    git(root, &["commit", "-qam", "Revision"]);
    let fresh = success(root, &["search", "Evidence", "notes [1].md"]);
    assert_eq!(fresh["results"], serde_json::json!([]));
    assert_ne!(fresh["revision"], first["revision"]);
    let old = success(root, &["show", hit["locator"].as_str().unwrap(), "-c", "1"]);
    assert_eq!(old["revision"], first["revision"]);
    assert_eq!(&old["results"][1], hit);
    assert_eq!(old["results"][0]["focus"], false);
    assert_eq!(old["results"][2]["text"], "Evidence β");
    assert_eq!(
        first,
        success(
            root,
            &[
                "search",
                "--rev",
                "HEAD~1",
                "Evidence",
                "notes [1].md",
                "-k",
                "1"
            ]
        )
    );
}

#[test]
fn errors_are_distinct_from_empty_results() {
    let tmp = repo();
    let root = tmp.path();
    fs::write(root.join("draft.md"), "Evidence").unwrap();
    for file in ["draft.md", "binary", "*.md", "../outside", "missing"] {
        let result = command(
            root,
            &["search", "Evidence", "-k", "1", "notes [1].md", file],
        );
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(serde_json::from_slice::<Value>(&result.stderr).unwrap()["error"].is_string());
    }
    let exact = success(root, &["search", "Evidence", "notes [1].md", "-k", "2"]);
    assert_eq!(exact["truncated"], false);
    let pin = exact["revision"].as_str().unwrap();
    for locator in [
        "HEAD:notes [1].md:1".to_string(),
        format!("{pin}:notes [1].md:0"),
        format!("{pin}:notes [1].md:5"),
        format!("{}:x:1", "0".repeat(pin.len())),
    ] {
        assert_eq!(command(root, &["show", &locator]).status.code(), Some(2));
    }
}

#[cfg(unix)]
#[test]
fn reject_symlinks_and_escape_terminal_controls() {
    let tmp = repo();
    let root = tmp.path();
    std::os::unix::fs::symlink("notes [1].md", root.join("alias")).unwrap();
    fs::write(root.join("test:notes"), "value \x1b[31mred\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "Special files"]);
    assert!(
        !command(root, &["search", "notes", "alias"])
            .status
            .success()
    );
    let data = success(root, &["search", "value", "test:notes"]);
    let locator = data["results"][0]["locator"].as_str().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_agz"))
        .current_dir(root)
        .args(["show", locator])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!output.stdout.contains(&27));
}
