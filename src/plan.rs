use crate::classify::{
    Category, KNOWN_DIR_LABELS, Kind, classify_file_name, classify_folder, folder_latest_modified,
};
use anyhow::{Context, Result, bail};
use chrono::{DateTime, Local};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct PlannedMove {
    pub source: PathBuf,
    pub destination: PathBuf,
    pub month: String,
    pub kind: Kind,
    pub final_name: String,
}

#[derive(Debug, Clone)]
pub struct SortPlan {
    pub source_root: PathBuf,
    pub dest_root: PathBuf,
    pub moves: Vec<PlannedMove>,
}

pub fn build_plan(source: &Path, dest: &Path) -> Result<SortPlan> {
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
    let mut moves: Vec<PlannedMove> = Vec::new();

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

        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_symlink = file_type.is_symlink();
        let is_dir = file_type.is_dir() && !is_symlink;

        if in_place && is_dir && is_month_label(&name) && looks_organized(&path) {
            continue;
        }

        let (modified, kind) = if is_dir {
            let modified = folder_latest_modified(&path);
            let kind = if is_app_bundle_name(&name) {
                Kind::File(Category::Apps)
            } else {
                Kind::Folder(classify_folder(&path))
            };
            (modified, kind)
        } else {
            let modified = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .unwrap_or_else(SystemTime::now);
            (modified, Kind::File(classify_file_name(&name)))
        };

        let month = month_label(modified);
        let parent = dest_root.join(&month).join(kind.label());
        let final_name = unique_name(&name, is_dir, &parent, &reserved);
        let destination = parent.join(&final_name);
        reserved.insert(dest_key(&destination));

        moves.push(PlannedMove {
            source: path,
            destination,
            month,
            kind,
            final_name,
        });
    }

    Ok(SortPlan {
        source_root,
        dest_root,
        moves,
    })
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

fn unique_name(original: &str, is_dir: bool, parent: &Path, reserved: &HashSet<String>) -> String {
    let mut suffix = 0u32;
    loop {
        let candidate = if suffix == 0 {
            original.to_string()
        } else {
            suffixed_name(original, suffix, is_dir)
        };
        let full = parent.join(&candidate);
        if !reserved.contains(&dest_key(&full)) && fs::symlink_metadata(&full).is_err() {
            return candidate;
        }
        suffix += 1;
    }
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
