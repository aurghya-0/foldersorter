use anyhow::Result;
use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, CommandFactory, Parser, Subcommand};
use console::style;
use foldersorter::execute::execute_plan;
use foldersorter::interactive;
use foldersorter::plan::build_plan;
use foldersorter::tree::{item_count, print_nothing_to_sort, print_preview};
use std::io::IsTerminal;
use std::path::PathBuf;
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
    after_help = "Examples:\n  foldersorter sort . --show-tree\n  foldersorter i ."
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
}

#[derive(Args)]
struct SortArgs {
    /// Folder to sort
    path: PathBuf,
    /// Sort into this folder instead of in place
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
    /// Show the planned folder tree before sorting
    #[arg(long)]
    show_tree: bool,
    /// Show the planned tree without moving anything
    #[arg(long)]
    dry_run: bool,
}

#[derive(Args)]
struct InteractiveArgs {
    /// Folder to sort (prompted if omitted)
    path: Option<PathBuf>,
    /// Sort into this folder instead of in place
    #[arg(long, value_name = "DIR")]
    dest: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Some(Commands::Sort(args)) => run_sort(args),
        Some(Commands::Interactive(args)) => interactive::run(args.path, args.dest),
        None => {
            if std::io::stdin().is_terminal() {
                interactive::run(None, None)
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

fn run_sort(args: SortArgs) -> Result<()> {
    let dest = args.dest.clone().unwrap_or_else(|| args.path.clone());
    let plan = build_plan(&args.path, &dest)?;

    if plan.moves.is_empty() {
        print_nothing_to_sort(&plan);
        return Ok(());
    }

    if args.show_tree || args.dry_run {
        print_preview(&plan);
    }

    if args.dry_run {
        println!();
        println!(
            "  {} {} {}",
            style("›").cyan().bold(),
            style("Dry run").bold().cyan(),
            style("· nothing was moved").dim()
        );
        return Ok(());
    }

    let report = execute_plan(&plan);
    if !report.failures.is_empty() {
        for (path, error) in &report.failures {
            eprintln!("  {} {}: {error}", style("✗").red().bold(), path.display());
        }
        anyhow::bail!(
            "{} of {} moves failed",
            report.failures.len(),
            plan.moves.len()
        );
    }

    println!();
    println!(
        "  {} {} in {}",
        style("✓").green().bold(),
        style(format!("Sorted {}", item_count(report.moved))).bold(),
        style(plan.dest_root.display()).dim()
    );
    Ok(())
}
