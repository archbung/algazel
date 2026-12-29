//! A bounded line scan. No index or inferred relationships.
use crate::{Evidence, Report, Snapshot, View, safe};
use anyhow::{Result, ensure};
use std::collections::BTreeSet;
use std::io::{self, Write};

const MIN_SHARED: usize = 2;

#[derive(serde::Serialize)]
pub(super) struct Suggestion {
    origin: &'static str,
    relevance: &'static str,
    matched_words: Vec<String>,
}

fn matches(row: &Evidence) -> &[String] {
    row.suggestion
        .as_ref()
        .map_or(&[], |s| s.matched_words.as_slice())
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().nth(2).is_some())
        .map(str::to_lowercase)
}

pub(super) fn rank(
    snapshot: &Snapshot,
    question: &str,
    paths: &[String],
    limit: usize,
) -> Result<Report> {
    ensure!(
        !question.contains(['\n', '\r']) && question.chars().count() <= 512,
        "use a single-line question of at most 512 characters"
    );
    let terms: BTreeSet<_> = words(question).collect();
    ensure!(
        terms.len() >= MIN_SHARED,
        "use two distinct words of at least three characters each, or try agz search"
    );
    let mut results: Vec<Evidence> = Vec::new();
    let mut files = Vec::new();
    let mut truncated = false;
    for path in paths {
        if files.contains(path) {
            continue;
        }
        let file = snapshot.document(path)?;
        files.push(path.clone());
        for (i, text) in file.text.lines().enumerate() {
            let shared: BTreeSet<_> = words(text).filter(|word| terms.contains(word)).collect();
            if shared.len() < MIN_SHARED {
                continue;
            }
            // Insert after equal scores, preserving file and line order.
            let position = results.partition_point(|r| matches(r).len() >= shared.len());
            if results.len() == limit {
                truncated = true;
                if position == limit {
                    continue;
                }
                results.pop();
            }
            let mut lead = Evidence::new(snapshot, &file, i + 1, text, true);
            lead.suggestion = Some(Suggestion {
                origin: "machine",
                relevance: "unchecked",
                matched_words: shared.into_iter().collect(),
            });
            results.insert(position, lead);
        }
    }
    Ok(Report {
        view: View::MachineLeads {
            files,
            minimum_shared_words: MIN_SHARED,
        },
        revision: snapshot.revision.clone(),
        results,
        truncated,
    })
}

pub(super) fn render(out: &mut impl Write, row: &Evidence) -> io::Result<()> {
    let preview: String = row.text.chars().take(120).collect();
    let cut = if preview.len() < row.text.len() {
        "…"
    } else {
        ""
    };
    writeln!(
        out,
        "\nMachine match · shared words {}",
        matches(row).join(", ")
    )?;
    writeln!(out, "  {}", safe(&row.locator))?;
    writeln!(out, "  {}{cut}", safe(&preview))
}
