use crate::execute::move_entry;
use anyhow::{Context, Result, bail};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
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
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create journal directory {}", parent.display())
            })?;
        }
        let text = serde_json::to_string_pretty(self)?;
        let temporary = temporary_path(path);
        let write = || -> std::io::Result<()> {
            let mut file = fs::File::create(&temporary)?;
            file.write_all(text.as_bytes())?;
            file.sync_all()?;
            fs::rename(&temporary, path)
        };
        if let Err(error) = write() {
            let _ = fs::remove_file(&temporary);
            return Err(error)
                .with_context(|| format!("failed to write undo journal {}", path.display()));
        }
        Ok(())
    }
}

fn temporary_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "journal".to_string());
    path.with_file_name(format!("{name}.tmp-{}", std::process::id()))
}

struct JournalLock {
    file: fs::File,
}

impl JournalLock {
    fn acquire(journal_path: &Path) -> Result<Self> {
        let lock_path = journal_path.with_extension("lock");
        if let Some(parent) = lock_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).with_context(|| {
                format!("failed to create journal directory {}", parent.display())
            })?;
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .with_context(|| format!("failed to open journal lock {}", lock_path.display()))?;
        file.lock()
            .with_context(|| format!("failed to lock journal {}", lock_path.display()))?;
        Ok(Self { file })
    }
}

impl Drop for JournalLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

pub fn new_run_id() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%3f").to_string()
}

pub fn append_run(journal_path: &Path, run: JournalRun) -> Result<()> {
    let _lock = JournalLock::acquire(journal_path)?;
    let mut journal = Journal::load(journal_path)?;
    journal.runs.push(run);
    journal.save(journal_path)
}

pub fn undo_run(
    journal_path: &Path,
    target: Option<&str>,
    dry_run: bool,
) -> Result<Option<UndoReport>> {
    let _lock = JournalLock::acquire(journal_path)?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn journal_save_is_atomic_and_roundtrips() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("journal.json");
        let mut journal = Journal::default();
        journal.runs.push(JournalRun {
            id: "run-1".to_string(),
            created_at: "2026-01-01T00:00:00+00:00".to_string(),
            source_root: dir.path().join("inbox"),
            dest_root: dir.path().join("inbox"),
            trash_dir: None,
            entries: vec![JournalEntry {
                from: dir.path().join("inbox").join("a.txt"),
                to: dir
                    .path()
                    .join("inbox")
                    .join("2026-01")
                    .join("Documents/a.txt"),
                dedupe: false,
            }],
            undone: false,
        });

        journal.save(&path).unwrap();
        let loaded = Journal::load(&path).unwrap();
        assert_eq!(loaded.runs.len(), 1);
        assert_eq!(loaded.runs[0].entries.len(), 1);

        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }
}
