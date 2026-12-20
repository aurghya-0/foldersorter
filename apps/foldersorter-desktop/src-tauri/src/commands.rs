//! Tauri commands. Everything here is a thin layer over the `foldersorter`
//! library: the app never shells out to the CLI binary.
//!
//! The app shares the CLI's config file and undo journal (honouring
//! `FOLDERSORTER_CONFIG_DIR`), so a sort done in the app can be undone from the
//! terminal and vice versa.

use foldersorter::classify::{ScanOptions, scan_folder};
use foldersorter::config::{Config, config_dir, config_path, journal_path};
use foldersorter::dates::DateSource;
use foldersorter::journal::{Journal, undo_run};
use foldersorter::plan::{DuplicatePolicy, PlanOptions, SortPlan, build_plan_with};
use foldersorter::runner::execute_plan_and_journal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use toml_edit::{DocumentMut, Item, Table, value};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    config_path: String,
    journal_path: String,
    data_dir: String,
    date: String,
    duplicates: String,
    ignore: Vec<String>,
    ignore_defaults: bool,
    extensions: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct SortRequest {
    path: String,
    #[serde(default)]
    dest: Option<String>,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    duplicates: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    source_root: String,
    dest_root: String,
    total: usize,
    deduplicated: usize,
    skipped: usize,
    counts: BTreeMap<String, usize>,
    months: Vec<MonthGroup>,
    duplicates: Vec<DuplicateItem>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthGroup {
    month: String,
    files: usize,
    categories: Vec<CategoryGroup>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroup {
    category: String,
    files: usize,
    items: Vec<ItemDto>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemDto {
    name: String,
    from: String,
    to: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateItem {
    source: String,
    existing: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    path: String,
    error: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SortOutcome {
    moved: usize,
    deduplicated: usize,
    failures: Vec<Failure>,
    journal_run_id: Option<String>,
    journal_error: Option<String>,
    source_root: String,
    dest_root: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoOutcome {
    run_id: String,
    source_root: String,
    dest_root: String,
    restored: usize,
    remaining: usize,
    dry_run: bool,
    failures: Vec<Failure>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    path: String,
    total_bytes: u64,
    total_files: usize,
    categories: Vec<UsageCategory>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageCategory {
    category: String,
    bytes: u64,
    files: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    from: String,
    to: String,
    dedupe: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    id: String,
    created_at: String,
    source_root: String,
    dest_root: String,
    entries: usize,
    undone: bool,
    moves: Vec<HistoryEntry>,
}

#[tauri::command]
pub fn app_info() -> Result<AppInfo, String> {
    app_info_sync()
}

#[tauri::command]
pub async fn save_defaults(date: String, duplicates: String) -> Result<AppInfo, String> {
    tauri::async_runtime::spawn_blocking(move || save_defaults_sync(&date, &duplicates))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn preview(request: SortRequest) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let plan = plan_for(&request)?;
        Ok(preview_for(&plan))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn sort(request: SortRequest) -> Result<SortOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let plan = plan_for(&request)?;
        let result = execute_plan_and_journal(&plan, &journal_path(), &config_dir());
        Ok(SortOutcome {
            moved: result.report.moved,
            deduplicated: result.report.deduped,
            failures: failures(result.report.failures),
            journal_run_id: result.journal_run_id,
            journal_error: result.journal_error,
            source_root: plan.source_root.display().to_string(),
            dest_root: plan.dest_root.display().to_string(),
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn undo(dry_run: bool) -> Result<Option<UndoOutcome>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let report = undo_run(&journal_path(), Some("last"), dry_run)
            .map_err(|error| format!("{error:#}"))?;
        Ok(report.map(|report| UndoOutcome {
            run_id: report.run_id,
            source_root: report.source_root.display().to_string(),
            dest_root: report.dest_root.display().to_string(),
            restored: report.restored,
            remaining: report.remaining,
            dry_run: report.dry_run,
            failures: failures(report.failures),
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn usage(path: String) -> Result<Usage, String> {
    tauri::async_runtime::spawn_blocking(move || usage_for(&path))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn history() -> Result<Vec<RunSummary>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let journal = Journal::load(&journal_path()).map_err(|error| format!("{error:#}"))?;
        Ok(journal
            .runs
            .iter()
            .rev()
            .take(25)
            .map(|run| RunSummary {
                id: run.id.clone(),
                created_at: run.created_at.clone(),
                source_root: run.source_root.display().to_string(),
                dest_root: run.dest_root.display().to_string(),
                entries: run.entries.len(),
                undone: run.undone,
                moves: run
                    .entries
                    .iter()
                    .map(|entry| HistoryEntry {
                        from: entry.from.display().to_string(),
                        to: entry.to.display().to_string(),
                        dedupe: entry.dedupe,
                    })
                    .collect(),
            })
            .collect())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn app_info_sync() -> Result<AppInfo, String> {
    let config = load_config()?;
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        config_path: config_path().display().to_string(),
        journal_path: journal_path().display().to_string(),
        data_dir: config_dir().display().to_string(),
        date: date_label(config.defaults.date).to_string(),
        duplicates: duplicates_label(config.defaults.duplicates).to_string(),
        ignore: config.ignore.clone(),
        ignore_defaults: config.ignore_defaults,
        extensions: config
            .extensions
            .iter()
            .map(|(extension, category)| (extension.clone(), category.file_dir().to_string()))
            .collect(),
    })
}

fn save_defaults_sync(date: &str, duplicates: &str) -> Result<AppInfo, String> {
    let date_source =
        DateSource::from_config(date).ok_or_else(|| format!("unknown date source '{date}'"))?;
    let policy = DuplicatePolicy::from_config(duplicates)
        .ok_or_else(|| format!("unknown duplicate policy '{duplicates}'"))?;

    // Validate the existing file before writing so a broken config is reported
    // instead of silently overwritten.
    load_config()?;

    let path = config_path();
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            format!(
                "failed to create config directory {}: {error}",
                parent.display()
            )
        })?;
    }
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(format!("failed to read config {}: {error}", path.display()));
        }
    };
    let mut document: DocumentMut = text
        .parse()
        .map_err(|error| format!("failed to parse config {}: {error}", path.display()))?;
    let defaults = document
        .as_table_mut()
        .entry("defaults")
        .or_insert_with(|| Item::Table(Table::new()));
    let Some(defaults) = defaults.as_table_mut() else {
        return Err(format!(
            "config {}: defaults must be a table",
            path.display()
        ));
    };
    defaults["date"] = value(date_label(date_source));
    defaults["duplicates"] = value(duplicates_label(policy));
    std::fs::write(&path, document.to_string())
        .map_err(|error| format!("failed to write config {}: {error}", path.display()))?;

    app_info_sync()
}

fn load_config() -> Result<Config, String> {
    Config::load_from(&config_path()).map_err(|error| format!("{error:#}"))
}

fn plan_options(date: Option<&str>, duplicates: Option<&str>) -> Result<PlanOptions, String> {
    let mut options = load_config()?.plan_options();
    if let Some(value) = date.filter(|value| !value.is_empty()) {
        options.date = DateSource::from_config(value)
            .ok_or_else(|| format!("unknown date source '{value}'"))?;
    }
    if let Some(value) = duplicates.filter(|value| !value.is_empty()) {
        options.duplicates = DuplicatePolicy::from_config(value)
            .ok_or_else(|| format!("unknown duplicate policy '{value}'"))?;
    }
    Ok(options)
}

fn plan_for(request: &SortRequest) -> Result<SortPlan, String> {
    let source = PathBuf::from(request.path.trim());
    if source.as_os_str().is_empty() {
        return Err("Choose a folder to sort first.".to_string());
    }
    let dest = request
        .dest
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| source.clone());
    let options = plan_options(request.date.as_deref(), request.duplicates.as_deref())?;
    build_plan_with(&source, &dest, &options).map_err(|error| format!("{error:#}"))
}

fn preview_for(plan: &SortPlan) -> Preview {
    let mut months: BTreeMap<String, BTreeMap<String, Vec<ItemDto>>> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();

    for item in &plan.moves {
        let label = item.kind.label().to_string();
        *counts.entry(label.clone()).or_default() += 1;
        months
            .entry(item.month.clone())
            .or_default()
            .entry(label)
            .or_default()
            .push(ItemDto {
                name: item.final_name.clone(),
                from: item.source.display().to_string(),
                to: item.destination.display().to_string(),
            });
    }

    Preview {
        source_root: plan.source_root.display().to_string(),
        dest_root: plan.dest_root.display().to_string(),
        total: plan.moves.len(),
        deduplicated: plan.deduped.len(),
        skipped: plan.skipped_duplicates.len(),
        counts,
        months: months
            .into_iter()
            .map(|(month, categories)| MonthGroup {
                files: categories.values().map(Vec::len).sum(),
                month,
                categories: categories
                    .into_iter()
                    .map(|(category, items)| CategoryGroup {
                        files: items.len(),
                        category,
                        items,
                    })
                    .collect(),
            })
            .collect(),
        duplicates: plan
            .deduped
            .iter()
            .map(|item| DuplicateItem {
                source: item.source.display().to_string(),
                existing: item.existing.display().to_string(),
            })
            .chain(plan.skipped_duplicates.iter().map(|item| DuplicateItem {
                source: item.source.display().to_string(),
                existing: item.existing.display().to_string(),
            }))
            .collect(),
    }
}

fn usage_for(path: &str) -> Result<Usage, String> {
    let path = PathBuf::from(path.trim());
    if path.as_os_str().is_empty() {
        return Err("Choose a folder first.".to_string());
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("cannot access {}: {error}", path.display()))?;
    if !metadata.is_dir() {
        return Err(format!("{} is not a directory", path.display()));
    }
    let path = std::path::absolute(&path)
        .map_err(|error| format!("failed to resolve {}: {error}", path.display()))?;

    let options = plan_options(None, None)?;
    let scan = scan_folder(
        &path,
        &ScanOptions {
            custom: &options.extensions,
            ignore: &options.ignore,
            date: None,
        },
    );

    let mut categories: Vec<_> = scan.space.categories().collect();
    categories.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

    Ok(Usage {
        path: path.display().to_string(),
        total_bytes: scan.space.total_bytes(),
        total_files: scan.space.total_files(),
        categories: categories
            .into_iter()
            .map(|(category, bytes, files)| UsageCategory {
                category: category.file_dir().to_string(),
                bytes,
                files,
            })
            .collect(),
    })
}

fn failures(items: Vec<(PathBuf, String)>) -> Vec<Failure> {
    items
        .into_iter()
        .map(|(path, error)| Failure {
            path: path.display().to_string(),
            error,
        })
        .collect()
}

fn date_label(source: DateSource) -> &'static str {
    match source {
        DateSource::Modified => "modified",
        DateSource::Created => "created",
        DateSource::Exif => "exif",
    }
}

fn duplicates_label(policy: DuplicatePolicy) -> &'static str {
    match policy {
        DuplicatePolicy::Rename => "rename",
        DuplicatePolicy::Skip => "skip",
        DuplicatePolicy::Dedupe => "dedupe",
    }
}
