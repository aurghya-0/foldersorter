use crate::classify::{
    Category, KNOWN_DIR_LABELS, Kind, ScanOptions, classify_file_name_with, scan_folder,
};
use crate::config::matches_ignore;
use crate::dates::{DateSource, file_date};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Local};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "cli", derive(clap::ValueEnum))]
pub enum DuplicatePolicy {
    #[default]
    Rename,
    Skip,
    Dedupe,
}

impl DuplicatePolicy {
    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "rename" | "keep" | "both" => Some(DuplicatePolicy::Rename),
            "skip" | "ignore" | "leave" => Some(DuplicatePolicy::Skip),
            "dedupe" | "deduplicate" | "trash" | "remove" => Some(DuplicatePolicy::Dedupe),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlanOptions {
    pub extensions: HashMap<String, Category>,
    pub ignore: Vec<String>,
    pub date: DateSource,
    pub duplicates: DuplicatePolicy,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            extensions: HashMap::new(),
            ignore: crate::config::default_ignore_patterns(),
            date: DateSource::default(),
            duplicates: DuplicatePolicy::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct PlannedMove {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub month: String,
    pub kind: Kind,
    pub final_name: String,
}

#[derive(Debug, Clone)]
pub struct PlannedDedupe {
    pub source: PathBuf,
    pub existing: PathBuf,
}

#[derive(Debug, Clone)]
pub struct SkippedDuplicate {
    pub source: PathBuf,
    pub existing: PathBuf,
}

#[derive(Debug, Clone)]
pub struct SortPlan {
    pub source_root: PathBuf,
    pub dest_root: PathBuf,
    pub moves: Vec<PlannedMove>,
    pub deduped: Vec<PlannedDedupe>,
    pub skipped_duplicates: Vec<SkippedDuplicate>,
}

impl SortPlan {
    pub fn is_empty(&self) -> bool {
        self.moves.is_empty() && self.deduped.is_empty() && self.skipped_duplicates.is_empty()
    }
}

pub fn build_plan(source: &Path, dest: &Path) -> Result<SortPlan> {
    build_plan_with(source, dest, &PlanOptions::default())
}

pub fn build_plan_with(source: &Path, dest: &Path, options: &PlanOptions) -> Result<SortPlan> {
    let source_root = std::path::absolute(source)
        .with_context(|| format!("failed to resolve path {}", source.display()))?;
    let dest_root = std::path::absolute(dest)
        .with_context(|| format!("failed to resolve path {}", dest.display()))?;

    let source_meta = fs::metadata(&source_root)
        .with_context(|| format!("cannot access {}", source_root.display()))?;
    if !source_meta.is_dir() {
        bail!("{} is not a directory", source.display());
    }
    if dest_root.exists() && !dest_root.is_dir() {
        bail!(
            "destination {} exists and is not a directory",
            dest.display()
        );
    }

    let in_place = eq_path(&source_root, &dest_root);
    let skip_entry_name = if !in_place && is_inside(&dest_root, &source_root) {
        let relative = relative_parts(&dest_root, &source_root);
        if relative.len() != 1 {
            bail!(
                "destination {} must not be nested inside a subfolder of {}",
                dest_root.display(),
                source_root.display()
            );
        }
        Some(relative[0].to_lowercase())
    } else {
        None
    };

    let mut reserved: HashSet<String> = HashSet::new();
    let mut planned: HashMap<String, PlannedPlacement> = HashMap::new();
    let mut moves: Vec<PlannedMove> = Vec::new();
    let mut deduped: Vec<PlannedDedupe> = Vec::new();
    let mut skipped_duplicates: Vec<SkippedDuplicate> = Vec::new();

    let mut children: Vec<fs::DirEntry> = fs::read_dir(&source_root)
        .with_context(|| format!("failed to read {}", source_root.display()))?
        .flatten()
        .collect();
    children.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());

    for entry in children {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let lower_name = name.to_lowercase();

        if skip_entry_name.as_deref() == Some(lower_name.as_str()) {
            continue;
        }
        if matches_ignore(&name, &options.ignore) {
            continue;
        }

        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_symlink = file_type.is_symlink();
        let is_dir = file_type.is_dir() && !is_symlink;

        if in_place && is_dir && is_month_label(&name) && looks_organized(&path) {
            continue;
        }

        let (modified, kind) = if is_dir {
            let scan = scan_folder(
                &path,
                &ScanOptions {
                    custom: &options.extensions,
                    ignore: &options.ignore,
                    date: Some(options.date),
                },
            );
            let modified = scan.latest.unwrap_or_else(SystemTime::now);
            let kind = if is_app_bundle_name(&name) {
                Kind::File(Category::Apps)
            } else {
                Kind::Folder(scan.kind)
            };
            (modified, kind)
        } else {
            let metadata = entry.metadata().ok();
            let modified = file_date(&path, metadata.as_ref(), options.date);
            let kind = Kind::File(classify_file_name_with(&name, &options.extensions));
            (modified, kind)
        };

        let month = month_label(modified);
        let parent = dest_root.join(&month).join(kind.label());
        let resolution = resolve_destination(
            &path,
            &name,
            is_dir,
            &parent,
            options.duplicates,
            &reserved,
            &planned,
        );

        match resolution {
            Resolution::Name(final_name) => {
                let destination = parent.join(&final_name);
                let key = dest_key(&destination);
                reserved.insert(key.clone());
                planned.insert(
                    key,
                    PlannedPlacement {
                        source: path.clone(),
                        destination: destination.clone(),
                    },
                );
                moves.push(PlannedMove {
                    source: path,
                    destination,
                    month,
                    kind,
                    final_name,
                });
            }
            Resolution::Skip(existing) => skipped_duplicates.push(SkippedDuplicate {
                source: path,
                existing,
            }),
            Resolution::Dedupe(existing) => deduped.push(PlannedDedupe {
                source: path,
                existing,
            }),
        }
    }

    Ok(SortPlan {
        source_root,
        dest_root,
        moves,
        deduped,
        skipped_duplicates,
    })
}

struct PlannedPlacement {
    source: PathBuf,
    destination: PathBuf,
}

enum Resolution {
    Name(String),
    Skip(PathBuf),
    Dedupe(PathBuf),
}

fn resolve_destination(
    source: &Path,
    name: &str,
    is_dir: bool,
    parent: &Path,
    policy: DuplicatePolicy,
    reserved: &HashSet<String>,
    planned: &HashMap<String, PlannedPlacement>,
) -> Resolution {
    let mut suffix = 0u32;
    loop {
        let candidate = if suffix == 0 {
            name.to_string()
        } else {
            suffixed_name(name, suffix, is_dir)
        };
        let full = parent.join(&candidate);
        let key = dest_key(&full);
        let conflict: Option<(PathBuf, PathBuf)> = if reserved.contains(&key) {
            planned
                .get(&key)
                .map(|placement| (placement.destination.clone(), placement.source.clone()))
        } else if fs::symlink_metadata(&full).is_ok() {
            Some((full.clone(), full.clone()))
        } else {
            None
        };

        let Some((existing_path, existing_source)) = conflict else {
            return Resolution::Name(candidate);
        };

        if policy != DuplicatePolicy::Rename && !is_dir && files_identical(source, &existing_source)
        {
            return match policy {
                DuplicatePolicy::Skip => Resolution::Skip(existing_path),
                DuplicatePolicy::Dedupe => Resolution::Dedupe(existing_path),
                DuplicatePolicy::Rename => unreachable!(),
            };
        }
        suffix += 1;
    }
}

pub fn files_identical(first: &Path, second: &Path) -> bool {
    let (Ok(first_meta), Ok(second_meta)) = (fs::metadata(first), fs::metadata(second)) else {
        return false;
    };
    if !first_meta.is_file() || !second_meta.is_file() || first_meta.len() != second_meta.len() {
        return false;
    }
    match (hash_file(first), hash_file(second)) {
        (Ok(first_hash), Ok(second_hash)) => first_hash == second_hash,
        _ => false,
    }
}

fn hash_file(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

pub fn month_label(time: SystemTime) -> String {
    DateTime::<Local>::from(time).format("%Y-%m").to_string()
}

pub fn is_month_label(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.len() != 7 || bytes[4] != b'-' {
        return false;
    }
    if !bytes[..4].iter().all(u8::is_ascii_digit) {
        return false;
    }
    if !bytes[5..].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let month: u32 = match name[5..].parse() {
        Ok(month) => month,
        Err(_) => return false,
    };
    (1..=12).contains(&month)
}

fn is_app_bundle_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}

fn looks_organized(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if KNOWN_DIR_LABELS
            .iter()
            .any(|label| label.eq_ignore_ascii_case(&name))
        {
            return true;
        }
    }
    false
}

fn suffixed_name(name: &str, suffix: u32, is_dir: bool) -> String {
    if is_dir {
        return format!("{name} ({suffix})");
    }
    let path = Path::new(name);
    match (path.file_stem(), path.extension()) {
        (Some(stem), Some(extension)) => format!(
            "{} ({suffix}).{}",
            stem.to_string_lossy(),
            extension.to_string_lossy()
        ),
        _ => format!("{name} ({suffix})"),
    }
}

fn case_insensitive_fs() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

fn dest_key(path: &Path) -> String {
    let text = path.to_string_lossy();
    if case_insensitive_fs() {
        text.to_lowercase()
    } else {
        text.to_string()
    }
}

fn ci_path(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if case_insensitive_fs() {
        PathBuf::from(text.to_lowercase())
    } else {
        path.to_path_buf()
    }
}

fn eq_path(a: &Path, b: &Path) -> bool {
    ci_path(a) == ci_path(b)
}

fn is_inside(child: &Path, parent: &Path) -> bool {
    ci_path(child).starts_with(ci_path(parent))
}

fn relative_parts(child: &Path, parent: &Path) -> Vec<String> {
    let child = ci_path(child);
    let parent = ci_path(parent);
    match child.strip_prefix(&parent) {
        Ok(relative) => relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .collect(),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn finds_identical_files_by_content() {
        let dir = tempdir().unwrap();
        let first = dir.path().join("first.txt");
        let second = dir.path().join("second.txt");
        let third = dir.path().join("third.txt");
        fs::write(&first, b"same bytes").unwrap();
        fs::write(&second, b"same bytes").unwrap();
        fs::write(&third, b"different!").unwrap();

        assert!(files_identical(&first, &second));
        assert!(!files_identical(&first, &third));
    }
}
