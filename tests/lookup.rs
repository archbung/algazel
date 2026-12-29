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

#[test]
fn question_leads_keep_provenance_and_distinguish_clipping() {
    let tmp = repo();
    let root = tmp.path();
    let path = "record 'A' 1.md";
    fs::write(
        root.join(path),
        "first\r\nsecond\r\nViolet sail TRIAL\r\nlast\r\n",
    )
    .unwrap();
    fs::write(root.join("copy"), "violet sail\nviolet sail\n").unwrap();
    fs::copy(root.join("copy"), root.join("twin")).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "Notes"]);
    let question = "Where was the violet sail trial?";
    let ties = success(root, &["ask", question, "twin", "copy"]);
    let tied = ties["results"].as_array().unwrap();
    assert_eq!(tied.len(), 4);
    assert_eq!(tied[0]["path"], "twin");
    assert_eq!(tied[0]["blob"], tied[2]["blob"]);
    assert_ne!(tied[0]["locator"], tied[2]["locator"]);
    let ask = ["ask", question, "copy", path, "copy", "-k", "2"];
    let data = success(root, &ask);
    assert_eq!(data["kind"], "machine_leads");
    assert_eq!(data["files"], serde_json::json!(["copy", path]));
    assert_eq!(data["truncated"], true);
    assert_eq!(data["results"][1]["line"], 1);
    let first = &data["results"][0];
    assert_eq!(first["suggestion"]["origin"], "machine");
    assert_eq!(first["suggestion"]["relevance"], "unchecked");
    assert_eq!(
        first["suggestion"]["matched_words"],
        serde_json::json!(["sail", "trial", "violet"])
    );
    assert_eq!(first["text"], "Violet sail TRIAL");
    assert_eq!(first["path"], path);
    let locator = first["locator"].as_str().unwrap();
    fs::write(root.join(path), "replacement").unwrap();
    git(root, &["commit", "-qam", "Move on"]);
    let window = success(root, &["show", locator, "-c", "0"]);
    assert_eq!(window["kind"], "source_window");
    assert_eq!(window["truncated"], false);
    assert_eq!(window["clipped_before"], true);
    assert_eq!(window["clipped_after"], true);
    let source = &window["results"][0];
    assert!(source.get("suggestion").is_none());
    for key in ["path", "line", "locator", "blob", "text"] {
        assert_eq!(source[key], first[key]);
    }
    let wider = success(root, &["show", locator]);
    assert_eq!(wider["clipped_before"], false);
    assert_eq!(wider["clipped_after"], false);
    assert_eq!(wider["results"].as_array().unwrap().len(), 4);
    let mut old = ask.to_vec();
    old.extend(["--rev", "HEAD~1"]);
    assert_eq!(data, success(root, &old));
}

#[test]
fn weak_or_invalid_input_never_returns_partial_evidence() {
    let tmp = repo();
    let root = tmp.path();
    let path = "notes [1].md";
    fs::write(
        root.join(path),
        "ÉTOILE bleue\nbleue étoile\nblues étoiles\n",
    )
    .unwrap();
    git(root, &["commit", "-qam", "Colors"]);
    let q = "Étoile bleue?";
    let data = success(root, &["ask", q, path, "-k", "2"]);
    assert_eq!(data["truncated"], false);
    assert_eq!(data["results"].as_array().unwrap().len(), 2);
    assert_eq!(data["results"][0]["line"], 1);
    let empty = success(root, &["ask", "blue star", path]);
    assert_eq!(empty["results"], serde_json::json!([]));
    for args in [
        vec!["ask", "star star", path],
        vec!["ask", "blue\nstar", path],
        vec!["ask", q, "-k", "1", path, "binary"],
        vec!["ask", q, "-k", "1", path, "absent"],
    ] {
        let result = command(root, &args);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(serde_json::from_slice::<Value>(&result.stderr).unwrap()["error"].is_string());
    }
}

#[test]
fn leads_do_not_authorize_a_conclusion_from_the_first_window() {
    let tmp = repo();
    let root = tmp.path();
    fs::write(
        root.join("hall"),
        "May visitors borrow a blue lantern overnight?\nYes.\nReturn to desk.\nDemonstration only.",
    )
    .unwrap();
    fs::write(
        root.join("desk"),
        "Blue lantern loans\nAsk the keeper.\nBring a card.\nReturn before dusk.",
    )
    .unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "Lanterns"]);
    let q = "Can visitors borrow a blue lantern overnight?";
    let literal = success(root, &["search", q, "hall", "desk"]);
    assert_eq!(literal["results"], serde_json::json!([]));
    let args = ["ask", q, "hall", "desk"];
    let hits = success(root, &args);
    let plain = |args: &[&str]| {
        let r = Command::new(env!("CARGO_BIN_EXE_agz"))
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success() && r.stderr.is_empty());
        String::from_utf8(r.stdout).unwrap()
    };
    let screen = plain(&args);
    assert!(screen.contains("Machine leads") && screen.contains("relevance unchecked"));
    for (i, qualification) in ["Demonstration only.", "Return before dusk."]
        .iter()
        .enumerate()
    {
        let locator = hits["results"][i]["locator"].as_str().unwrap();
        assert!(screen.contains(locator));
        let narrow = plain(&["show", locator]);
        assert!(narrow.contains("later lines omitted") && !narrow.contains(qualification));
        let expanded = plain(&["show", locator, "-c", "3"]);
        assert!(expanded.contains(qualification) && !expanded.contains("omitted"));
    }
}
