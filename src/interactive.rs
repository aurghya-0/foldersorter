use crate::classify::{ScanOptions, scan_folder};
use crate::plan::{PlanOptions, SortPlan, build_plan_with};
use crate::tree::{
    item_count, print_found, print_nothing_to_sort, print_preview, print_space_summary,
};
use anyhow::Result;
use console::{Style, style};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Confirm, Input, Select};
use std::io::ErrorKind;
use std::path::PathBuf;

pub fn run(path: Option<PathBuf>, dest: Option<PathBuf>, plan_options: PlanOptions) -> Result<()> {
    print_banner();
    let prompt_theme = theme();

    let source = match path {
        Some(path) => path,
        None => match prompt_path(&prompt_theme)? {
            Some(path) => path,
            None => {
                print_cancelled();
                return Ok(());
            }
        },
    };
    let dest = dest.unwrap_or_else(|| source.clone());

    let space = scan_folder(
        &source,
        &ScanOptions {
            custom: &plan_options.extensions,
            ignore: &plan_options.ignore,
            date: None,
        },
    );
    print_space_summary(&source, &space.space);

    let plan = match build_plan_with(&source, &dest, &plan_options) {
        Ok(plan) => plan,
        Err(error) => {
            println!(
                "\n  {} {}",
                style("✗").red().bold(),
                style(format!("{error:#}")).red()
            );
            return Ok(());
        }
    };

    if plan.is_empty() {
        print_nothing_to_sort(&plan);
        return Ok(());
    }

    print_found(&plan);
    println!();

    let options = [
        "Show tree preview, then sort",
        "Show tree preview only",
        "Sort now without preview",
        "Cancel",
    ];
    let choice = match Select::with_theme(&prompt_theme)
        .with_prompt("What next?")
        .items(&options)
        .default(0)
        .interact()
    {
        Ok(choice) => choice,
        Err(error) if is_interrupt(&error) => {
            print_cancelled();
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };

    let prompt = format!("{}?", plan_action(plan_action_parts(&plan)));
    match choice {
        0 => {
            print_preview(&plan);
            println!();
            if confirm(&prompt_theme, &prompt, true)? {
                perform(&plan);
            } else {
                print_cancelled();
            }
        }
        1 => {
            print_preview(&plan);
            println!();
            println!(
                "  {} {}",
                style("›").cyan().bold(),
                style("Preview only. No files were moved.").dim()
            );
        }
        2 => {
            println!();
            if confirm(&prompt_theme, &prompt, true)? {
                perform(&plan);
            } else {
                print_cancelled();
            }
        }
        _ => print_cancelled(),
    }

    Ok(())
}

fn plan_action_parts(plan: &SortPlan) -> Vec<String> {
    let mut parts = Vec::new();
    if !plan.moves.is_empty() {
        parts.push(format!("Move {}", item_count(plan.moves.len())));
    }
    if !plan.deduped.is_empty() {
        let count = plan.deduped.len();
        parts.push(format!(
            "Remove {} identical duplicate{}",
            count,
            if count == 1 { "" } else { "s" }
        ));
    }
    if parts.is_empty() {
        parts.push("Apply plan".to_string());
    }
    parts
}

fn plan_action(parts: Vec<String>) -> String {
    match parts.as_slice() {
        [single] => single.clone(),
        [first, rest @ ..] => {
            let mut text = first.clone();
            for part in rest {
                text.push_str(" and ");
                text.push_str(part);
            }
            text
        }
        [] => "Apply plan".to_string(),
    }
}

fn print_banner() {
    println!();
    println!("  {}", style("FolderSorter").bold().cyan());
    println!(
        "  {}",
        style("Organize a folder by month and file type.").dim()
    );
    println!();
}

fn theme() -> ColorfulTheme {
    ColorfulTheme {
        defaults_style: Style::new().for_stderr().cyan(),
        prompt_style: Style::new().for_stderr().bold(),
        prompt_prefix: style("?".to_string()).for_stderr().cyan().bold(),
        prompt_suffix: style("›".to_string()).for_stderr().dim(),
        success_prefix: style("✓".to_string()).for_stderr().green().bold(),
        success_suffix: style("·".to_string()).for_stderr().dim(),
        error_prefix: style("✗".to_string()).for_stderr().red().bold(),
        error_style: Style::new().for_stderr().red(),
        hint_style: Style::new().for_stderr().dim(),
        values_style: Style::new().for_stderr().cyan(),
        active_item_style: Style::new().for_stderr().cyan().bold(),
        inactive_item_style: Style::new().for_stderr(),
        active_item_prefix: style("›".to_string()).for_stderr().cyan().bold(),
        inactive_item_prefix: style(" ".to_string()).for_stderr(),
        checked_item_prefix: style("✓".to_string()).for_stderr().green().bold(),
        unchecked_item_prefix: style("·".to_string()).for_stderr().dim(),
        picked_item_prefix: style("›".to_string()).for_stderr().cyan(),
        unpicked_item_prefix: style(" ".to_string()).for_stderr(),
    }
}

fn prompt_path(theme: &ColorfulTheme) -> Result<Option<PathBuf>> {
    loop {
        let input: String = match Input::with_theme(theme)
            .with_prompt("Folder to sort")
            .default(".".to_string())
            .interact_text()
        {
            Ok(input) => input,
            Err(error) if is_interrupt(&error) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let trimmed = input.trim().trim_matches('"').trim();
        let candidate = if trimmed.is_empty() {
            PathBuf::from(".")
        } else {
            PathBuf::from(trimmed)
        };
        if candidate.is_dir() {
            return Ok(Some(candidate));
        }
        println!(
            "  {} {}",
            style("✗").red().bold(),
            style(format!("{} is not a directory", candidate.display())).red()
        );
    }
}

fn confirm(theme: &ColorfulTheme, prompt: &str, default: bool) -> Result<bool> {
    match Confirm::with_theme(theme)
        .with_prompt(prompt)
        .default(default)
        .interact()
    {
        Ok(answer) => Ok(answer),
        Err(error) if is_interrupt(&error) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn is_interrupt(error: &dialoguer::Error) -> bool {
    match error {
        dialoguer::Error::IO(io_error) => io_error.kind() == ErrorKind::Interrupted,
    }
}

fn print_cancelled() {
    println!();
    println!(
        "  {} {}",
        style("›").cyan().bold(),
        style("Cancelled. No files were moved.").dim()
    );
}

fn perform(plan: &SortPlan) {
    let journal_path = crate::config::journal_path();
    let config_dir = crate::config::config_dir();
    let outcome = crate::runner::execute_plan_and_journal(plan, &journal_path, &config_dir);
    let report = outcome.report;

    println!();
    if report.moved > 0 || report.deduped == 0 {
        println!(
            "  {} {} in {}",
            style("✓").green().bold(),
            style(format!("Moved {}", item_count(report.moved))).bold(),
            style(plan.dest_root.display()).dim()
        );
    }
    if report.deduped > 0 {
        println!(
            "  {} {}",
            style("✓").green().bold(),
            style(format!(
                "Removed {} identical duplicate{} (recoverable with foldersorter undo)",
                report.deduped,
                if report.deduped == 1 { "" } else { "s" }
            ))
            .bold()
        );
    }
    if !plan.skipped_duplicates.is_empty() {
        let count = plan.skipped_duplicates.len();
        println!(
            "  {} {}",
            style("•").cyan().bold(),
            style(format!(
                "Skipped {} identical duplicate{}",
                count,
                if count == 1 { "" } else { "s" }
            ))
            .dim()
        );
    }
    for (path, error) in &report.failures {
        eprintln!("  {} {}: {error}", style("✗").red().bold(), path.display());
    }
    if !report.failures.is_empty() {
        println!(
            "  {} {}",
            style("!").yellow().bold(),
            style(format!(
                "{} of {} operations failed.",
                report.failures.len(),
                plan.moves.len() + plan.deduped.len()
            ))
            .yellow()
        );
    }
    if let Some(error) = &outcome.journal_error {
        eprintln!(
            "  {} {}",
            style("!").yellow().bold(),
            style(format!("Undo journal not saved: {error}")).yellow()
        );
    }
}
