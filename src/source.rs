use anyhow::{Context, Result, bail, ensure};
use std::path::Path;
use std::process::Command;

const MAX_BYTES: usize = 8 * 1024 * 1024;

pub struct Snapshot<'a> {
    repo: &'a Path,
    pub revision: String,
}

pub struct Document<'a> {
    pub path: &'a str,
    pub blob: String,
    pub text: String,
}

fn git(repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let mut cmd = Command::new("git");
    // Don't let a caller's Git worktree or object store override --repo.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            cmd.env_remove(key);
        }
    }
    let output = cmd
        .current_dir(repo)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["--no-replace-objects", "--literal-pathspecs"])
        .args(args)
        .output()
        .context("cannot start Git in the selected repository")?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args[0],
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

pub fn is_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

impl<'a> Snapshot<'a> {
    pub fn open(repo: &'a Path, rev: &str) -> Result<Self> {
        ensure!(
            repo.join(".git").exists(),
            "choose a Git worktree root with --repo"
        );
        ensure!(!rev.is_empty(), "empty revision");
        let commit = format!("{rev}^{{commit}}");
        let resolved = git(
            repo,
            &["rev-parse", "--verify", "--end-of-options", &commit],
        )
        .context("cannot resolve local commit")?;
        let revision = std::str::from_utf8(&resolved)?.trim().to_owned();
        ensure!(is_oid(&revision), "unexpected commit identifier");
        Ok(Self { repo, revision })
    }

    pub fn document<'b>(&self, path: &'b str) -> Result<Document<'b>> {
        ensure!(
            !path.chars().any(char::is_control)
                && path.split('/').all(|p| !matches!(p, "" | "." | "..")),
            "use a repository-relative file path"
        );
        let entry = git(
            self.repo,
            &["ls-tree", "--full-tree", "-lz", &self.revision, "--", path],
        )?;
        let Some((header, name)) = std::str::from_utf8(&entry)?.split_once('\t') else {
            bail!("file not found at this revision: {path}");
        };
        let fields: Vec<_> = header.split_ascii_whitespace().collect();
        ensure!(
            fields.len() == 4
                && matches!(fields[0], "100644" | "100755")
                && fields[1] == "blob"
                && name.strip_suffix('\0') == Some(path),
            "expected one regular tracked file: {path}"
        );
        let size = fields[3].parse::<usize>()?;
        ensure!(size <= MAX_BYTES, "file exceeds 8 MiB: {path}");
        let blob = fields[2].to_owned();
        let bytes = git(self.repo, &["cat-file", "blob", &blob])?;
        ensure!(
            bytes.len() == size && !bytes.contains(&0),
            "invalid text file: {path}"
        );
        let text = String::from_utf8(bytes).with_context(|| format!("expected UTF-8: {path}"))?;
        Ok(Document { path, blob, text })
    }
}
