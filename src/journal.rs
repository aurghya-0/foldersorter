use crate::execute::move_entry;
use anyhow::{Context, Result, bail};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Journal {
    #[serde(default)]
    pub runs: Vec<JournalRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalRun {
    pub id: String,
    pub created_at: String,
    pub source_root: PathBuf,
    pub dest_root: PathBuf,
    #[serde(default)]
    pub trash_dir: Option<PathBuf>,
    #[serde(default)]
    pub entries: Vec<JournalEntry>,
    #[serde(default)]
    pub undone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub from: PathBuf,
    pub to: PathBuf,
    #[serde(default)]
    pub dedupe: bool,
}

#[derive(Debug, Clone)]
pub struct UndoReport {
    pub run_id: String,
    pub source_root: PathBuf,
    pub dest_root: PathBuf,
    pub restored: usize,
    pub failures: Vec<(PathBuf, String)>,
    pub remaining: usize,
    pub dry_run: bool,
    pub entries: Vec<JournalEntry>,
}

impl Journal {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read undo journal {}", path.display()))?;
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        serde_json::from_str(&text)
            .with_context(|| format!("failed to parse undo journal {}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create journal directory {}", parent.display())
            })?;
        }
        let text = serde_json::to_string_pretty(self)?;
        fs::write(path, text)
            .with_context(|| format!("failed to write undo journal {}", path.display()))?;
        Ok(())
    }
}

pub fn new_run_id() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%3f").to_string()
}

pub fn append_run(journal_path: &Path, run: JournalRun) -> Result<()> {
    let mut journal = Journal::load(journal_path)?;
    journal.runs.push(run);
    journal.save(journal_path)
}

pub fn undo_run(
    journal_path: &Path,
    target: Option<&str>,
    dry_run: bool,
) -> Result<Option<UndoReport>> {
    let mut journal = Journal::load(journal_path)?;
    let active: Vec<usize> = journal
        .runs
        .iter()
        .enumerate()
        .filter(|(_, run)| !run.undone && !run.entries.is_empty())
        .map(|(index, _)| index)
        .collect();

    if active.is_empty() {
        return Ok(None);
    }
    let run_index = select_run(&active, target)?;

    let run_id;
    let source_root;
    let dest_root;
    let attempted: Vec<JournalEntry>;
    let mut restored = 0usize;
    let mut failures: Vec<(PathBuf, String)> = Vec::new();
    let remaining;

    {
        let run = &mut journal.runs[run_index];
        run_id = run.id.clone();
        source_root = run.source_root.clone();
        dest_root = run.dest_root.clone();
        attempted = run.entries.iter().rev().cloned().collect();

        for entry in &attempted {
            if fs::symlink_metadata(&entry.to).is_err() {
                failures.push((entry.to.clone(), "moved item no longer exists".to_string()));
                continue;
            }
            if fs::symlink_metadata(&entry.from).is_ok() {
                failures.push((
                    entry.from.clone(),
                    "original path is already occupied".to_string(),
                ));
                continue;
            }
            if dry_run {
                restored += 1;
                continue;
            }
            if let Some(parent) = entry.from.parent()
                && let Err(error) = fs::create_dir_all(parent)
            {
                failures.push((entry.from.clone(), error.to_string()));
                continue;
            }
            match move_entry(&entry.to, &entry.from) {
                Ok(()) => {
                    restored += 1;
                    if let Some(position) = run
                        .entries
                        .iter()
                        .position(|item| item.from == entry.from && item.to == entry.to)
                    {
                        run.entries.remove(position);
                    }
                    cleanup_empty_parents(
                        &entry.to,
                        &run.dest_root,
                        run.trash_dir.as_deref(),
                        entry.dedupe,
                    );
                }
                Err(error) => failures.push((entry.from.clone(), error.to_string())),
            }
        }

        remaining = if dry_run {
            run.entries.len().saturating_sub(restored)
        } else {
            run.entries.len()
        };
        if !dry_run && run.entries.is_empty() {
            run.undone = true;
        }
    }

    if !dry_run {
        journal.save(journal_path)?;
    }

    Ok(Some(UndoReport {
        run_id,
        source_root,
        dest_root,
        restored,
        failures,
        remaining,
        dry_run,
        entries: attempted,
    }))
}

fn select_run(active: &[usize], target: Option<&str>) -> Result<usize> {
    match target.map(str::trim) {
        None | Some("") | Some("last") => Ok(*active.last().expect("active is non-empty")),
        Some(value) => {
            let number: usize = value.parse().with_context(|| {
                format!(
                    "invalid undo target '{value}': expected 'last' or a run number (1 = most recent)"
                )
            })?;
            if number == 0 || number > active.len() {
                bail!(
                    "undo target {number} is out of range: {} run(s) can be undone",
                    active.len()
                );
            }
            Ok(active[active.len() - number])
        }
    }
}

fn cleanup_empty_parents(to: &Path, dest_root: &Path, trash_dir: Option<&Path>, dedupe: bool) {
    let mut current = to.parent().map(Path::to_path_buf);
    while let Some(dir) = current {
        if dedupe {
            let Some(trash_dir) = trash_dir else {
                break;
            };
            if dir == trash_dir {
                let _ = fs::remove_dir(&dir);
                break;
            }
            if !dir.starts_with(trash_dir) {
                break;
            }
            if fs::remove_dir(&dir).is_err() {
                break;
            }
        } else {
            if dir == dest_root || !dir.starts_with(dest_root) {
                break;
            }
            if fs::remove_dir(&dir).is_err() {
                break;
            }
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}
