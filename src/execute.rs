use crate::plan::{SortPlan, files_identical};
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Completed {
    pub from: PathBuf,
    pub to: PathBuf,
    pub dedupe: bool,
}

#[derive(Debug, Default)]
pub struct ExecutionReport {
    pub moved: usize,
    pub deduped: usize,
    pub failures: Vec<(PathBuf, String)>,
    pub completed: Vec<Completed>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExecutionOptions<'a> {
    pub trash_dir: Option<&'a Path>,
}

pub fn execute_plan(plan: &SortPlan) -> ExecutionReport {
    execute_plan_with(plan, &ExecutionOptions::default())
}

pub fn execute_plan_with(plan: &SortPlan, options: &ExecutionOptions<'_>) -> ExecutionReport {
    let mut report = ExecutionReport::default();

    for item in &plan.moves {
        if let Some(parent) = item.destination.parent()
            && let Err(error) = fs::create_dir_all(parent)
        {
            report
                .failures
                .push((item.source.clone(), error.to_string()));
            continue;
        }
        if fs::symlink_metadata(&item.destination).is_ok() {
            report.failures.push((
                item.source.clone(),
                format!("destination already exists: {}", item.destination.display()),
            ));
            continue;
        }
        match move_entry(&item.source, &item.destination) {
            Ok(()) => {
                report.moved += 1;
                report.completed.push(Completed {
                    from: item.source.clone(),
                    to: item.destination.clone(),
                    dedupe: false,
                });
            }
            Err(error) => report
                .failures
                .push((item.source.clone(), error.to_string())),
        }
    }

    let mut reserved_trash: HashSet<String> = HashSet::new();
    for duplicate in &plan.deduped {
        let Some(trash_dir) = options.trash_dir else {
            report.failures.push((
                duplicate.source.clone(),
                "no trash directory configured for dedupe".to_string(),
            ));
            continue;
        };
        if fs::metadata(&duplicate.source).is_err() {
            report.failures.push((
                duplicate.source.clone(),
                "source duplicate no longer exists".to_string(),
            ));
            continue;
        }
        if !files_identical(&duplicate.source, &duplicate.existing) {
            report.failures.push((
                duplicate.source.clone(),
                format!(
                    "source no longer matches existing duplicate {}",
                    duplicate.existing.display()
                ),
            ));
            continue;
        }
        if let Err(error) = fs::create_dir_all(trash_dir) {
            report
                .failures
                .push((duplicate.source.clone(), error.to_string()));
            continue;
        }
        let name = duplicate
            .source
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "duplicate".to_string());
        let target = unique_trash_path(trash_dir, &name, &mut reserved_trash);
        match move_entry(&duplicate.source, &target) {
            Ok(()) => {
                report.deduped += 1;
                report.completed.push(Completed {
                    from: duplicate.source.clone(),
                    to: target,
                    dedupe: true,
                });
            }
            Err(error) => report
                .failures
                .push((duplicate.source.clone(), error.to_string())),
        }
    }

    report
}

fn unique_trash_path(dir: &Path, name: &str, reserved: &mut HashSet<String>) -> PathBuf {
    for suffix in 0u32.. {
        let candidate = if suffix == 0 {
            name.to_string()
        } else {
            suffixed_name(name, suffix)
        };
        let full = dir.join(&candidate);
        let key = full.to_string_lossy().to_lowercase();
        if !reserved.contains(&key) && fs::symlink_metadata(&full).is_err() {
            reserved.insert(key);
            return full;
        }
    }
    unreachable!("suffix loop is unbounded")
}

fn suffixed_name(name: &str, suffix: u32) -> String {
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

pub fn move_entry(source: &Path, destination: &Path) -> io::Result<()> {
    if fs::rename(source, destination).is_ok() {
        return Ok(());
    }

    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return move_symlink(source, destination);
    }
    if metadata.file_type().is_dir() {
        if let Err(error) = copy_dir(source, destination) {
            let _ = fs::remove_dir_all(destination);
            return Err(error);
        }
        if let Err(error) = fs::remove_dir_all(source) {
            let _ = fs::remove_dir_all(destination);
            return Err(error);
        }
    } else {
        if let Err(error) = copy_file_with_times(source, destination, &metadata) {
            let _ = fs::remove_file(destination);
            return Err(error);
        }
        if let Err(error) = fs::remove_file(source) {
            let _ = fs::remove_file(destination);
            return Err(error);
        }
    }

    Ok(())
}

fn move_symlink(source: &Path, destination: &Path) -> io::Result<()> {
    let target = fs::read_link(source)?;
    let target = resolve_link_target(source, &target);
    if let Err(error) = create_symlink(&target, destination) {
        let _ = remove_symlink(destination);
        return Err(error);
    }
    if let Err(error) = remove_symlink(source) {
        let _ = remove_symlink(destination);
        return Err(error);
    }
    Ok(())
}

/// Relative link targets are resolved against the link's own directory so a
/// link keeps pointing at the same place after it is moved or copied.
fn resolve_link_target(link: &Path, target: &Path) -> PathBuf {
    if target.is_absolute() {
        return target.to_path_buf();
    }
    match link.parent() {
        Some(parent) => parent.join(target),
        None => target.to_path_buf(),
    }
}

#[cfg(unix)]
fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn create_symlink(target: &Path, link: &Path) -> io::Result<()> {
    let is_dir = fs::metadata(target)
        .map(|meta| meta.is_dir())
        .unwrap_or(false);
    if is_dir {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

#[cfg(not(any(unix, windows)))]
fn create_symlink(_target: &Path, _link: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "creating symlinks is not supported on this platform",
    ))
}

fn remove_symlink(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(file_error) => match fs::remove_dir(path) {
            Ok(()) => Ok(()),
            Err(_) => Err(file_error),
        },
    }
}

fn copy_file_with_times(
    source: &Path,
    destination: &Path,
    metadata: &fs::Metadata,
) -> io::Result<()> {
    fs::copy(source, destination)?;
    let mut times = fs::FileTimes::new();
    let mut has_times = false;
    if let Ok(modified) = metadata.modified() {
        times = times.set_modified(modified);
        has_times = true;
    }
    if let Ok(accessed) = metadata.accessed() {
        times = times.set_accessed(accessed);
        has_times = true;
    }
    if has_times {
        let file = fs::OpenOptions::new().write(true).open(destination)?;
        file.set_times(times)?;
    }
    Ok(())
}

fn copy_dir(source: &Path, destination: &Path) -> io::Result<()> {
    copy_dir_tree(source, destination, source, destination)
}

fn copy_dir_tree(
    source: &Path,
    destination: &Path,
    source_root: &Path,
    destination_root: &Path,
) -> io::Result<()> {
    fs::create_dir_all(destination)?;

    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let file_type = entry.file_type()?;

        if file_type.is_symlink() {
            let target = fs::read_link(&from)?;
            let resolved = resolve_link_target(&from, &target);
            // Internal relative links should follow the copied tree, not
            // point back at the original one.
            let mapped = match resolved.strip_prefix(source_root) {
                Ok(relative) => destination_root.join(relative),
                Err(_) => resolved,
            };
            create_symlink(&mapped, &to)?;
        } else if file_type.is_dir() {
            copy_dir_tree(&from, &to, source_root, destination_root)?;
        } else if file_type.is_file() {
            let metadata = entry.metadata()?;
            copy_file_with_times(&from, &to, &metadata)?;
        } else {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("cannot copy special file {}", from.display()),
            ));
        }
    }

    if let Ok(directory_metadata) = fs::metadata(source)
        && let Ok(handle) = open_dir_for_times(destination)
    {
        let mut times = fs::FileTimes::new();
        let mut has_times = false;
        if let Ok(modified) = directory_metadata.modified() {
            times = times.set_modified(modified);
            has_times = true;
        }
        if let Ok(accessed) = directory_metadata.accessed() {
            times = times.set_accessed(accessed);
            has_times = true;
        }
        if has_times {
            let _ = handle.set_times(times);
        }
    }

    if let Ok(directory_metadata) = fs::metadata(source) {
        let _ = fs::set_permissions(destination, directory_metadata.permissions());
    }

    Ok(())
}

#[cfg(unix)]
fn open_dir_for_times(path: &Path) -> io::Result<fs::File> {
    fs::File::open(path)
}

#[cfg(windows)]
fn open_dir_for_times(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    fs::OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::FileTimes;
    use std::time::{Duration, SystemTime};
    use tempfile::tempdir;

    #[test]
    fn copy_fallback_preserves_file_timestamps() {
        let dir = tempdir().unwrap();
        let source = dir.path().join("source");
        fs::create_dir_all(source.join("nested")).unwrap();
        let nested_file = source.join("nested").join("notes.txt");
        fs::write(&nested_file, b"content").unwrap();

        let old_time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&nested_file)
            .unwrap();
        file.set_times(FileTimes::new().set_modified(old_time))
            .unwrap();
        drop(file);

        let destination = dir.path().join("destination");
        copy_dir(&source, &destination).unwrap();

        let copied = destination.join("nested").join("notes.txt");
        assert_eq!(fs::metadata(&copied).unwrap().modified().unwrap(), old_time);
    }

    #[cfg(unix)]
    #[test]
    fn copy_fallback_preserves_symlinks() {
        use std::os::unix::fs::symlink;

        let dir = tempdir().unwrap();
        let source = dir.path().join("source");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("target.txt"), b"target").unwrap();
        symlink("target.txt", source.join("link.txt")).unwrap();

        let destination = dir.path().join("destination");
        copy_dir(&source, &destination).unwrap();

        let link = destination.join("link.txt");
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            fs::read_link(&link).unwrap(),
            destination.join("target.txt")
        );
        assert_eq!(fs::read_to_string(&link).unwrap(), "target");
    }
}
