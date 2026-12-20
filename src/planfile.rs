use crate::classify::Kind;
use crate::plan::{PlannedDedupe, PlannedMove, SkippedDuplicate, SortPlan};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const PLAN_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PlanFile {
    schema_version: u32,
    source_root: PathBuf,
    dest_root: PathBuf,
    #[serde(default)]
    moves: Vec<PlanMoveFile>,
    #[serde(default)]
    deduped: Vec<PlanDuplicateFile>,
    #[serde(default)]
    skipped_duplicates: Vec<PlanDuplicateFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PlanMoveFile {
    source: PathBuf,
    destination: PathBuf,
    month: String,
    category: String,
    name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PlanDuplicateFile {
    source: PathBuf,
    existing: PathBuf,
}

impl From<&SortPlan> for PlanFile {
    fn from(plan: &SortPlan) -> Self {
        Self {
            schema_version: PLAN_SCHEMA_VERSION,
            source_root: plan.source_root.clone(),
            dest_root: plan.dest_root.clone(),
            moves: plan
                .moves
                .iter()
                .map(|item| PlanMoveFile {
                    source: item.source.clone(),
                    destination: item.destination.clone(),
                    month: item.month.clone(),
                    category: item.kind.label().to_string(),
                    name: item.final_name.clone(),
                })
                .collect(),
            deduped: plan
                .deduped
                .iter()
                .map(|item| PlanDuplicateFile {
                    source: item.source.clone(),
                    existing: item.existing.clone(),
                })
                .collect(),
            skipped_duplicates: plan
                .skipped_duplicates
                .iter()
                .map(|item| PlanDuplicateFile {
                    source: item.source.clone(),
                    existing: item.existing.clone(),
                })
                .collect(),
        }
    }
}

impl PlanFile {
    fn into_plan(self) -> Result<SortPlan> {
        if self.schema_version != PLAN_SCHEMA_VERSION {
            bail!(
                "unsupported plan schema version {} (expected {})",
                self.schema_version,
                PLAN_SCHEMA_VERSION
            );
        }
        let mut moves = Vec::new();
        for item in self.moves {
            let kind = Kind::from_label(&item.category).with_context(|| {
                format!("unknown category label '{}' in plan file", item.category)
            })?;
            moves.push(PlannedMove {
                source: item.source,
                destination: item.destination,
                month: item.month,
                kind,
                final_name: item.name,
            });
        }
        Ok(SortPlan {
            source_root: self.source_root,
            dest_root: self.dest_root,
            moves,
            deduped: self
                .deduped
                .into_iter()
                .map(|item| PlannedDedupe {
                    source: item.source,
                    existing: item.existing,
                })
                .collect(),
            skipped_duplicates: self
                .skipped_duplicates
                .into_iter()
                .map(|item| SkippedDuplicate {
                    source: item.source,
                    existing: item.existing,
                })
                .collect(),
        })
    }
}

pub fn plan_to_value(plan: &SortPlan) -> Result<serde_json::Value> {
    serde_json::to_value(PlanFile::from(plan)).context("failed to serialize plan")
}

pub fn write_plan_file(plan: &SortPlan, path: &Path) -> Result<()> {
    let file = PlanFile::from(plan);
    let text = serde_json::to_string_pretty(&file)?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    fs::write(path, text).with_context(|| format!("failed to write plan file {}", path.display()))
}

pub fn read_plan_file(path: &Path) -> Result<SortPlan> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("failed to read plan file {}", path.display()))?;
    let file: PlanFile = serde_json::from_str(&text)
        .with_context(|| format!("failed to parse plan file {}", path.display()))?;
    file.into_plan()
        .with_context(|| format!("invalid plan file {}", path.display()))
}
