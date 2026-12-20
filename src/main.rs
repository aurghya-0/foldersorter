use anyhow::{Context, Result, bail};
use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, CommandFactory, Parser, Subcommand};
use console::style;
use foldersorter::classify::{ScanOptions, SpaceSummary, scan_folder};
use foldersorter::config::{Config, config_dir, journal_path};
use foldersorter::dates::DateSource;
use foldersorter::interactive;
use foldersorter::journal::{UndoReport, undo_run};
use foldersorter::plan::{DuplicatePolicy, PlanOptions, SortPlan, build_plan_with};
use foldersorter::planfile::{plan_to_value, read_plan_file, write_plan_file};
use foldersorter::runner::{RunResult, execute_plan_and_journal};
use foldersorter::tree::{
    item_count, print_nothing_to_sort, print_preview, print_space_summary, summary_counts,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const CLI_STYLES: Styles = Styles::styled()
    .header(AnsiColor::Cyan.on_default().bold())
    .usage(AnsiColor::Cyan.on_default().bold())
    .literal(AnsiColor::Cyan.on_default().bold())
    .placeholder(AnsiColor::White.on_default())
    .valid(AnsiColor::Green.on_default())
    .invalid(AnsiColor::Yellow.on_default())
    .error(AnsiColor::Red.on_default().bold());

#[derive(Parser)]
#[command(
    name = "foldersorter",
    version,
    about = "Organize a folder into month/year and file type folders",
    styles = CLI_STYLES,
    after_help = "Examples:\n  foldersorter sort . --show-tree\n  foldersorter sort . --dry-run --plan-out plan.json\n  foldersorter apply plan.json\n  foldersorter undo last\n  foldersorter usage .\n  foldersorter i ."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Sort a folder in one command
    Sort(SortArgs),
    /// Guided interactive mode
    #[command(visible_alias = "i")]
    Interactive(InteractiveArgs),
    /// Apply a plan JSON file written by --plan-out
    Apply(ApplyArgs),
    /// Revert moves from the most recent sort run
    Undo(UndoArgs),
    /// Show how much space each file category takes under a folder
    Usage(UsageArgs),
}

#[derive(Args)]
struct SortArgs {
    /// Folder to sort
    path: PathBuf,
    /// Sort into this folder instead of in place
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
    /// Show the planned folder tree before sorting
    #[arg(long, overrides_with = "no_show_tree")]
    show_tree: bool,
    /// Do not show the tree even if config enables show_tree
    #[arg(long, overrides_with = "show_tree")]
    no_show_tree: bool,
    /// Show the planned tree without moving anything
    #[arg(long, overrides_with = "no_dry_run")]
    dry_run: bool,
    /// Apply the sort even if config enables dry_run
    #[arg(long, overrides_with = "dry_run")]
    no_dry_run: bool,
    /// Date source used for grouping: modified, created, or exif
    #[arg(long, value_enum)]
    date: Option<DateSource>,
    /// Conflict handling for identical destination files: rename, skip, or dedupe
    #[arg(long, value_enum)]
    duplicates: Option<DuplicatePolicy>,
    /// Write the planned moves to a JSON file
    #[arg(long, value_name = "FILE")]
    plan_out: Option<PathBuf>,
    /// Print machine-readable JSON instead of styled output
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct InteractiveArgs {
    /// Folder to sort (prompted if omitted)
    path: Option<PathBuf>,
    /// Sort into this folder instead of in place
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
    /// Date source used for grouping: modified, created, or exif
    #[arg(long, value_enum)]
    date: Option<DateSource>,
    /// Conflict handling for identical destination files: rename, skip, or dedupe
    #[arg(long, value_enum)]
    duplicates: Option<DuplicatePolicy>,
}

#[derive(Args)]
struct ApplyArgs {
    /// Plan JSON file written by --plan-out
    plan: PathBuf,
    /// Show what would happen without moving anything
    #[arg(long)]
    dry_run: bool,
    /// Print machine-readable JSON instead of styled output
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct UndoArgs {
    /// Which run to undo: "last" (default) or a 1-based run number (1 = most recent)
    #[arg(default_value = "last")]
    target: String,
    /// Show what would be restored without moving anything
    #[arg(long)]
    dry_run: bool,
    /// Print machine-readable JSON instead of styled output
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct UsageArgs {
    /// Folder to inspect (defaults to the current directory)
    path: Option<PathBuf>,
    /// Print machine-readable JSON instead of styled output
    #[arg(long)]
    json: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Commands::Sort(args)) => run_sort(args),
        Some(Commands::Interactive(args)) => {
            run_interactive(args.path, args.dest, args.date, args.duplicates)
        }
        Some(Commands::Apply(args)) => run_apply(args),
        Some(Commands::Undo(args)) => run_undo(args),
        Some(Commands::Usage(args)) => run_usage(args),
        None => {
            if std::io::stdin().is_terminal() {
                run_interactive(None, None, None, None)
            } else {
                let _ = Cli::command().print_help();
                println!();
                Ok(())
            }
        }
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!(
                "  {} {} {error:#}",
                style("✗").red().bold(),
                style("Error:").red().bold()
            );
            ExitCode::FAILURE
        }
    }
}

fn build_plan_options(
    config: &Config,
    date: Option<DateSource>,
    duplicates: Option<DuplicatePolicy>,
) -> PlanOptions {
    let mut options = config.plan_options();
    if let Some(date) = date {
        options.date = date;
    }
    if let Some(duplicates) = duplicates {
        options.duplicates = duplicates;
    }
    options
}

fn run_interactive(
    path: Option<PathBuf>,
    dest: Option<PathBuf>,
    date: Option<DateSource>,
    duplicates: Option<DuplicatePolicy>,
) -> Result<()> {
    let config = Config::load_default()?;
    let options = build_plan_options(&config, date, duplicates);
    interactive::run(path, dest, options)
}

fn run_sort(args: SortArgs) -> Result<()> {
    let config = Config::load_default()?;
    let options = build_plan_options(&config, args.date, args.duplicates);
    let dest = args.dest.clone().unwrap_or_else(|| args.path.clone());
    let plan = build_plan_with(&args.path, &dest, &options)?;

    if let Some(plan_path) = &args.plan_out {
        write_plan_file(&plan, plan_path)?;
        if !args.json {
            println!(
                "\n  {} {}",
                style("Plan saved to").dim(),
                style(plan_path.display()).cyan()
            );
        }
    }

    let show_tree = args.show_tree || (config.defaults.show_tree && !args.no_show_tree);
    let dry_run = args.dry_run || (config.defaults.dry_run && !args.no_dry_run);

    if plan.is_empty() {
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&result_json(&plan, None, false)?)?
            );
        } else {
            print_nothing_to_sort(&plan);
        }
        return Ok(());
    }

    if !args.json && (show_tree || dry_run) {
        print_preview(&plan);
    }

    if dry_run {
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&result_json(&plan, None, false)?)?
            );
        } else {
            println!();
            println!(
                "  {} {} {}",
                style("›").cyan().bold(),
                style("Dry run").bold().cyan(),
                style("· nothing was moved").dim()
            );
        }
        return Ok(());
    }

    let result = execute_plan_and_journal(&plan, &journal_path(), &config_dir());

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result_json(&plan, Some(&result), true)?)?
        );
        check_failures(&plan, &result)?;
        return Ok(());
    }

    print_run_result(&plan, &result, "Sorted")
}

fn run_apply(args: ApplyArgs) -> Result<()> {
    let plan = read_plan_file(&args.plan)?;

    if plan.is_empty() {
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&result_json(&plan, None, false)?)?
            );
        } else {
            print_nothing_to_sort(&plan);
        }
        return Ok(());
    }

    if args.dry_run {
        if args.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&result_json(&plan, None, false)?)?
            );
        } else {
            print_preview(&plan);
            println!();
            println!(
                "  {} {} {}",
                style("›").cyan().bold(),
                style("Dry run").bold().cyan(),
                style("· nothing was moved").dim()
            );
        }
        return Ok(());
    }

    let result = execute_plan_and_journal(&plan, &journal_path(), &config_dir());

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&result_json(&plan, Some(&result), true)?)?
        );
        check_failures(&plan, &result)?;
        return Ok(());
    }

    print_run_result(&plan, &result, "Applied")
}

fn run_usage(args: UsageArgs) -> Result<()> {
    let config = Config::load_default()?;
    let path = args.path.unwrap_or_else(|| PathBuf::from("."));
    let metadata =
        std::fs::metadata(&path).with_context(|| format!("cannot access {}", path.display()))?;
    if !metadata.is_dir() {
        bail!("{} is not a directory", path.display());
    }
    let path = std::path::absolute(&path)
        .with_context(|| format!("failed to resolve path {}", path.display()))?;

    let options = config.plan_options();
    let scan = scan_folder(
        &path,
        &ScanOptions {
            custom: &options.extensions,
            ignore: &options.ignore,
            date: None,
        },
    );

    if args.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&space_json(&path, &scan.space))?
        );
        return Ok(());
    }

    if scan.space.total_files() == 0 {
        println!();
        println!(
            "  {} {}",
            style("›").cyan().bold(),
            style("No files found").bold()
        );
        println!("  {}", style(path.display()).dim());
        println!();
        return Ok(());
    }

    print_space_summary(&path, &scan.space);
    println!();
    Ok(())
}

fn space_json(path: &Path, space: &SpaceSummary) -> Value {
    let mut categories: Vec<_> = space.categories().collect();
    categories.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    json!({
        "path": path.display().to_string(),
        "total_bytes": space.total_bytes(),
        "files": space.total_files(),
        "categories": categories
            .into_iter()
            .map(|(category, bytes, files)| json!({
                "category": category.file_dir(),
                "bytes": bytes,
                "files": files,
            }))
            .collect::<Vec<_>>(),
    })
}

fn run_undo(args: UndoArgs) -> Result<()> {
    let journal_file = journal_path();
    let report = undo_run(&journal_file, Some(args.target.as_str()), args.dry_run)?;

    if args.json {
        let value = match &report {
            None => json!({
                "undone_run": null,
                "dry_run": args.dry_run,
                "restored": 0,
                "remaining": 0,
                "failures": [],
            }),
            Some(report) => undo_json(report),
        };
        println!("{}", serde_json::to_string_pretty(&value)?);
        if let Some(report) = &report
            && !report.failures.is_empty()
            && !report.dry_run
        {
            bail!("{} item(s) could not be restored", report.failures.len());
        }
        return Ok(());
    }

    match report {
        None => {
            println!();
            println!(
                "  {} {}",
                style("›").cyan().bold(),
                style("Nothing to undo").bold()
            );
            println!(
                "  {}",
                style(format!(
                    "No recorded sort runs in {}",
                    journal_file.display()
                ))
                .dim()
            );
        }
        Some(report) => {
            println!();
            println!(
                "  {} {}",
                style("Undo").bold().cyan(),
                style(format!("· run {}", report.run_id)).dim()
            );
            println!("  {}", style(report.source_root.display()).dim());
            println!();

            let mark = if report.dry_run {
                style("›").cyan().bold()
            } else {
                style("✓").green().bold()
            };
            let verb = if report.dry_run {
                "Would restore"
            } else {
                "Restored"
            };
            if report.failures.is_empty() {
                println!(
                    "  {} {}",
                    mark,
                    style(format!("{verb} {}", item_count(report.restored))).bold()
                );
            } else {
                println!(
                    "  {} {} {}",
                    mark,
                    style(format!("{verb} {}", item_count(report.restored))).bold(),
                    style(format!("· {} failed", report.failures.len())).yellow()
                );
            }
            for (path, error) in &report.failures {
                eprintln!("  {} {}: {error}", style("✗").red().bold(), path.display());
            }
            if !report.failures.is_empty() {
                println!();
                println!(
                    "  {} {}",
                    style("!").yellow().bold(),
                    style(format!(
                        "{} item{} could not be restored; the run remains in the journal.",
                        report.failures.len(),
                        if report.failures.len() == 1 { "" } else { "s" }
                    ))
                    .yellow()
                );
            } else if report.dry_run {
                println!();
                println!(
                    "  {} {}",
                    style("›").cyan().bold(),
                    style("Dry run · journal unchanged").dim()
                );
            } else {
                println!("  {}", style("Run marked as undone.").dim());
            }
            if !report.failures.is_empty() && !report.dry_run {
                bail!("{} item(s) could not be restored", report.failures.len());
            }
        }
    }
    Ok(())
}

fn undo_json(report: &UndoReport) -> Value {
    json!({
        "undone_run": report.run_id,
        "source_root": report.source_root.display().to_string(),
        "dest_root": report.dest_root.display().to_string(),
        "dry_run": report.dry_run,
        "restored": report.restored,
        "remaining": report.remaining,
        "failures": report
            .failures
            .iter()
            .map(|(path, error)| json!({"path": path.display().to_string(), "error": error}))
            .collect::<Vec<_>>(),
    })
}

fn result_json(plan: &SortPlan, result: Option<&RunResult>, applied: bool) -> Result<Value> {
    let mut value = plan_to_value(plan)?;
    let object = value.as_object_mut().expect("plan JSON is an object");
    let counts: BTreeMap<String, usize> = summary_counts(plan).into_iter().collect();
    object.insert("total".to_string(), json!(plan.moves.len()));
    object.insert("counts".to_string(), json!(counts));
    object.insert("applied".to_string(), json!(applied));
    match result {
        Some(result) => {
            object.insert("moved".to_string(), json!(result.report.moved));
            object.insert("deduplicated".to_string(), json!(result.report.deduped));
            object.insert(
                "failures".to_string(),
                json!(
                    result
                        .report
                        .failures
                        .iter()
                        .map(|(path, error)| json!({
                            "path": path.display().to_string(),
                            "error": error,
                        }))
                        .collect::<Vec<_>>()
                ),
            );
            object.insert("journal_run_id".to_string(), json!(result.journal_run_id));
            if let Some(error) = &result.journal_error {
                object.insert("journal_error".to_string(), json!(error));
            }
        }
        None => {
            object.insert("moved".to_string(), json!(0));
            object.insert("deduplicated".to_string(), json!(0));
            object.insert("failures".to_string(), json!([]));
            object.insert("journal_run_id".to_string(), json!(null));
        }
    }
    Ok(value)
}

fn check_failures(plan: &SortPlan, result: &RunResult) -> Result<()> {
    let total = plan.moves.len() + plan.deduped.len();
    if !result.report.failures.is_empty() {
        bail!(
            "{} of {} operations failed",
            result.report.failures.len(),
            total
        );
    }
    Ok(())
}

fn print_run_result(plan: &SortPlan, result: &RunResult, verb: &str) -> Result<()> {
    let report = &result.report;
    println!();
    if report.moved > 0 {
        println!(
            "  {} {} in {}",
            style("✓").green().bold(),
            style(format!("{verb} {}", item_count(report.moved))).bold(),
            style(plan.dest_root.display()).dim()
        );
    } else if report.deduped == 0 && report.failures.is_empty() {
        println!(
            "  {} {}",
            style("›").cyan().bold(),
            style("No files were moved").dim()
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
    if result.journal_run_id.is_some() {
        println!(
            "  {} {}",
            style("›").cyan().bold(),
            style("Undo available with: foldersorter undo").dim()
        );
    }
    if let Some(error) = &result.journal_error {
        eprintln!(
            "  {} {}",
            style("!").yellow().bold(),
            style(format!("Undo journal not saved: {error}")).yellow()
        );
    }
    if !report.failures.is_empty() {
        for (path, error) in &report.failures {
            eprintln!("  {} {}: {error}", style("✗").red().bold(), path.display());
        }
    }
    check_failures(plan, result)
}
