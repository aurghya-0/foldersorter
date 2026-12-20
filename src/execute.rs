use crate::plan::SortPlan;
use std::fs;
use std::io;
use std::path::Path;

#[derive(Debug, Default)]
pub struct ExecutionReport {
    pub moved: usize,
    pub failures: Vec<(std::path::PathBuf, String)>,
}

pub fn execute_plan(plan: &SortPlan) -> ExecutionReport {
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
        match move_entry(&item.source, &item.destination) {
            Ok(()) => report.moved += 1,
            Err(error) => report
                .failures
                .push((item.source.clone(), error.to_string())),
        }
    }

    report
}

pub fn move_entry(source: &Path, destination: &Path) -> io::Result<()> {
    if fs::rename(source, destination).is_ok() {
        return Ok(());
    }

    let metadata = fs::symlink_metadata(source)?;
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
        if let Err(error) = fs::copy(source, destination) {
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

fn copy_dir(source: &Path, destination: &Path) -> io::Result<()> {
    fs::create_dir_all(destination)?;

    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let from = entry.path();
        let to = destination.join(entry.file_name());
        let metadata = fs::metadata(&from)?;

        if metadata.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }

    Ok(())
}
