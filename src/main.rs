mod source;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use serde::Serialize;
use serde_json::json;
use source::{Document, Snapshot};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

#[derive(Parser)]
#[command(
    name = "agz",
    version,
    about = "Find and reopen lines in local Git snapshots"
)]
struct Cli {
    /// Worktree root. Paths are relative to this directory.
    #[arg(long, global = true, default_value = ".")]
    repo: PathBuf,
    /// Print structured evidence.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Search explicitly named files for a case-sensitive literal.
    Search {
        #[arg(long, default_value = "HEAD")]
        rev: String,
        /// Maximum matching lines across all files.
        #[arg(short = 'k', long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=100))]
        limit: u32,
        text: String,
        #[arg(required = true)]
        files: Vec<String>,
    },
    /// Reopen a full COMMIT:PATH:LINE locator from search.
    Show {
        locator: String,
        /// Extra lines before and after the cited line.
        #[arg(short, long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(0..=50))]
        context: u32,
    },
}

#[derive(Serialize)]
struct Evidence {
    locator: String,
    path: String,
    blob: String,
    line: usize,
    text: String,
    focus: bool,
}

impl Evidence {
    fn new(snapshot: &Snapshot, file: &Document, line: usize, text: &str, focus: bool) -> Self {
        Self {
            locator: format!("{}:{}:{line}", snapshot.revision, file.path),
            path: file.path.to_owned(),
            blob: file.blob.clone(),
            line,
            text: text.to_owned(),
            focus,
        }
    }
}

#[derive(Serialize)]
struct Report {
    revision: String,
    results: Vec<Evidence>,
    truncated: bool,
}

fn run(cli: &Cli) -> Result<Report> {
    let mut results = vec![];
    let mut truncated = false;
    let snapshot = match &cli.command {
        Action::Search {
            rev,
            limit,
            text,
            files,
        } => {
            ensure!(
                !text.is_empty() && !text.contains(['\n', '\r']),
                "choose a nonempty single-line literal"
            );
            let snapshot = Snapshot::open(&cli.repo, rev)?;
            for path in files {
                // Validate every requested file, even after reaching the display limit.
                let file = snapshot.document(path)?;
                for (i, line) in file.text.lines().enumerate() {
                    if line.contains(text) {
                        if results.len() == *limit as usize {
                            truncated = true;
                            break;
                        }
                        results.push(Evidence::new(&snapshot, &file, i + 1, line, true));
                    }
                }
            }
            snapshot
        }
        Action::Show { locator, context } => {
            let error = "expected a full COMMIT:PATH:LINE from search";
            let (rev, rest) = locator.split_once(':').context(error)?;
            let (path, number) = rest.rsplit_once(':').context(error)?;
            let line = number.parse::<usize>().context(error)?;
            ensure!(source::is_oid(rev) && line > 0, error);
            let snapshot = Snapshot::open(&cli.repo, rev)?;
            ensure!(
                snapshot.revision.eq_ignore_ascii_case(rev),
                "expected a commit ID"
            );
            let file = snapshot.document(path)?;
            let start = line.saturating_sub(*context as usize).max(1);
            let end = line.saturating_add(*context as usize);
            for (i, content) in file.text.lines().enumerate().take(end).skip(start - 1) {
                results.push(Evidence::new(
                    &snapshot,
                    &file,
                    i + 1,
                    content,
                    i + 1 == line,
                ));
            }
            ensure!(
                results.iter().any(|r| r.focus),
                "no line {line} at this revision"
            );
            snapshot
        }
    };
    Ok(Report {
        revision: snapshot.revision,
        results,
        truncated,
    })
}

fn safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() && c != '\t' {
                '�'
            } else {
                c
            }
        })
        .collect()
}

fn render(cli: &Cli, report: Report) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if cli.json {
        serde_json::to_writer(&mut out, &report)?;
        return writeln!(out);
    }
    if report.results.is_empty() {
        writeln!(
            out,
            "No literal match in the selected files at {}.",
            report.revision
        )?;
    }
    if let Action::Show { locator, .. } = &cli.command {
        writeln!(out, "{}", safe(locator))?;
    }
    for row in report.results {
        match cli.command {
            Action::Search { .. } => writeln!(out, "{}  {}", safe(&row.locator), safe(&row.text))?,
            Action::Show { .. } => writeln!(
                out,
                "{} {:>5} | {}",
                if row.focus { ">" } else { " " },
                row.line,
                safe(&row.text)
            )?,
        }
    }
    if report.truncated {
        writeln!(
            out,
            "Additional matches omitted. Narrow the query or raise --limit."
        )?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(&cli) {
        Ok(report) => match render(&cli, report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("agz: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            let message = format!("{e:#}");
            if cli.json {
                eprintln!("{}", json!({"error": message}));
            } else {
                eprintln!("agz: {}", safe(&message));
            }
            ExitCode::from(2)
        }
    }
}
