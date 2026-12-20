use crate::execute::{ExecutionOptions, ExecutionReport, execute_plan_with};
use crate::journal::{JournalEntry, JournalRun, append_run, new_run_id};
use crate::plan::SortPlan;
use chrono::Local;
use std::path::Path;

#[derive(Debug)]
pub struct RunResult {
    pub report: ExecutionReport,
    pub journal_run_id: Option<String>,
    pub journal_error: Option<String>,
}

pub fn execute_plan_and_journal(
    plan: &SortPlan,
    journal_path: &Path,
    config_dir: &Path,
) -> RunResult {
    let run_id = new_run_id();
    let trash_dir = if plan.deduped.is_empty() {
        None
    } else {
        Some(config_dir.join("trash").join(&run_id))
    };

    let report = execute_plan_with(
        plan,
        &ExecutionOptions {
            trash_dir: trash_dir.as_deref(),
        },
    );

    let mut journal_run_id = None;
    let mut journal_error = None;

    if !report.completed.is_empty() {
        let entries: Vec<JournalEntry> = report
            .completed
            .iter()
            .map(|completed| JournalEntry {
                from: completed.from.clone(),
                to: completed.to.clone(),
                dedupe: completed.dedupe,
            })
            .collect();
        let run = JournalRun {
            id: run_id.clone(),
            created_at: Local::now().to_rfc3339(),
            source_root: plan.source_root.clone(),
            dest_root: plan.dest_root.clone(),
            trash_dir: trash_dir.clone(),
            entries,
            undone: false,
        };
        match append_run(journal_path, run) {
            Ok(()) => journal_run_id = Some(run_id),
            Err(error) => journal_error = Some(error.to_string()),
        }
    }

    RunResult {
        report,
        journal_run_id,
        journal_error,
    }
}
