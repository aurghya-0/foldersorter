use crate::classify::SpaceSummary;
use crate::plan::SortPlan;
use console::style;
use std::collections::BTreeMap;
use std::path::Path;

type CategoryKey = (u8, u8, String);
type MonthTree = BTreeMap<CategoryKey, Vec<String>>;

pub fn render_plan_tree(plan: &SortPlan) -> String {
    let mut months: BTreeMap<String, MonthTree> = BTreeMap::new();

    for item in &plan.moves {
        let (tier, rank) = item.kind.order();
        months
            .entry(item.month.clone())
            .or_default()
            .entry((tier, rank, item.kind.label().to_string()))
            .or_default()
            .push(item.final_name.clone());
    }

    let mut out = String::new();
    out.push_str(&style(root_label(&plan.dest_root)).bold().to_string());
    out.push('\n');

    let month_total = months.len();
    for (month_index, (month, categories)) in months.iter().enumerate() {
        let month_last = month_index + 1 == month_total;
        let month_name = style(format!("{month}/")).cyan().bold().to_string();
        push_line(&mut out, "", &month_name, month_last);
        let month_prefix = indent_segment(month_last);

        let category_total = categories.len();
        for (category_index, ((_, _, label), files)) in categories.iter().enumerate() {
            let category_last = category_index + 1 == category_total;
            let category_name = style(format!("{label}/")).bold().to_string();
            push_line(&mut out, &month_prefix, &category_name, category_last);
            let category_prefix = format!("{month_prefix}{}", indent_segment(category_last));

            let mut sorted_files: Vec<&String> = files.iter().collect();
            sorted_files.sort_by_key(|name| name.to_lowercase());

            let file_total = sorted_files.len();
            for (file_index, file) in sorted_files.iter().enumerate() {
                let file_last = file_index + 1 == file_total;
                push_line(&mut out, &category_prefix, file, file_last);
            }
        }
    }

    out
}

fn push_line(out: &mut String, prefix: &str, name: &str, last: bool) {
    out.push_str(prefix);
    out.push_str(&branch(last));
    out.push_str(name);
    out.push('\n');
}

fn branch(last: bool) -> String {
    style(if last { "└── " } else { "├── " }).dim().to_string()
}

fn indent_segment(last: bool) -> String {
    style(if last { "    " } else { "│   " }).dim().to_string()
}

fn root_label(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    if name.ends_with('\\') || name.ends_with('/') {
        name
    } else {
        format!("{name}/")
    }
}

pub fn summary_counts(plan: &SortPlan) -> Vec<(String, usize)> {
    let mut counts: BTreeMap<(u8, u8, String), usize> = BTreeMap::new();
    for item in &plan.moves {
        let (tier, rank) = item.kind.order();
        *counts
            .entry((tier, rank, item.kind.label().to_string()))
            .or_insert(0) += 1;
    }
    counts
        .into_iter()
        .map(|((_, _, label), count)| (label, count))
        .collect()
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

pub fn space_rows(space: &SpaceSummary) -> Vec<(String, u64, usize)> {
    let mut rows: Vec<(String, u64, usize)> = space
        .categories()
        .map(|(category, bytes, files)| (category.file_dir().to_string(), bytes, files))
        .collect();
    rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    rows
}

pub fn print_space_summary(path: &Path, space: &SpaceSummary) {
    let total = space.total_bytes();
    let total_files = space.total_files();
    if total == 0 && total_files == 0 {
        return;
    }

    println!();
    println!("  {}", style("Space by category").bold().cyan());
    println!("  {}", style(path.display()).dim());
    println!();

    let rows = space_rows(space);
    let label_width = rows
        .iter()
        .map(|(label, _, _)| label.chars().count())
        .chain(std::iter::once("Total".len()))
        .max()
        .unwrap_or(0);
    let size_width = rows
        .iter()
        .map(|(_, bytes, _)| format_bytes(*bytes).len())
        .chain(std::iter::once(format_bytes(total).len()))
        .max()
        .unwrap_or(0);

    for (label, bytes, files) in &rows {
        let percent = if total == 0 {
            0.0
        } else {
            *bytes as f64 * 100.0 / total as f64
        };
        println!(
            "  {label:<label_width$}  {}  {}  {}",
            style(format!("{:>size_width$}", format_bytes(*bytes)))
                .cyan()
                .bold(),
            style(format!("{percent:>5.1}%")).dim(),
            style(format!(
                "{files} file{}",
                if *files == 1 { "" } else { "s" }
            ))
            .dim()
        );
    }

    println!(
        "  {}",
        style("─".repeat(label_width + 2 + size_width + 2 + 6 + 2 + 8)).dim()
    );
    println!(
        "  {:<label_width$}  {}  {}",
        style("Total").bold(),
        style(format!("{:>size_width$}", format_bytes(total)))
            .cyan()
            .bold(),
        style(format!(
            "{total_files} file{}",
            if total_files == 1 { "" } else { "s" }
        ))
        .dim()
    );
}

pub fn item_count(count: usize) -> String {
    if count == 1 {
        "1 item".to_string()
    } else {
        format!("{count} items")
    }
}

pub fn print_summary(plan: &SortPlan) {
    let counts = summary_counts(plan);
    if counts.is_empty() {
        return;
    }

    let total = plan.moves.len();
    let label_width = counts
        .iter()
        .map(|(label, _)| label.chars().count())
        .chain(std::iter::once("Total".len()))
        .max()
        .unwrap_or(0);
    let count_width = counts
        .iter()
        .map(|(_, count)| count.to_string().len())
        .chain(std::iter::once(total.to_string().len()))
        .max()
        .unwrap_or(1);

    for (label, count) in &counts {
        println!(
            "  {label:<label_width$}  {}",
            style(format!("{count:>count_width$}")).cyan().bold()
        );
    }
    println!(
        "  {}",
        style("─".repeat(label_width + 2 + count_width)).dim()
    );
    println!(
        "  {}  {}",
        style(format!("{:<label_width$}", "Total")).bold(),
        style(format!("{total:>count_width$}")).cyan().bold()
    );
}

pub fn print_preview(plan: &SortPlan) {
    println!();
    println!("  {}", style("Planned layout").bold().cyan());
    println!("  {}", style(plan.dest_root.display()).dim());
    println!();
    for line in render_plan_tree(plan).lines() {
        println!("  {line}");
    }
    println!();
    print_summary(plan);
    print_duplicate_notes(plan);
}

pub fn print_found(plan: &SortPlan) {
    println!();
    println!(
        "  {} {}",
        style("Found").bold(),
        style(item_count(plan.moves.len())).cyan().bold()
    );
    println!("  {}", style(plan.source_root.display()).dim());
    println!();
    print_summary(plan);
    print_duplicate_notes(plan);
}

pub fn print_duplicate_notes(plan: &SortPlan) {
    if !plan.deduped.is_empty() {
        println!();
        println!(
            "  {} {}",
            style("Duplicates to remove").bold(),
            style(format!("({})", plan.deduped.len())).cyan().bold()
        );
        for item in &plan.deduped {
            println!(
                "  {} {} {}",
                style("•").cyan(),
                item.source.display(),
                style(format!("· identical to {}", item.existing.display())).dim()
            );
        }
    }
    if !plan.skipped_duplicates.is_empty() {
        println!();
        println!(
            "  {} {}",
            style("Duplicates skipped").bold(),
            style(format!("({})", plan.skipped_duplicates.len()))
                .cyan()
                .bold()
        );
        for item in &plan.skipped_duplicates {
            println!(
                "  {} {} {}",
                style("•").cyan(),
                item.source.display(),
                style(format!("· identical to {}", item.existing.display())).dim()
            );
        }
    }
}

pub fn print_nothing_to_sort(plan: &SortPlan) {
    println!();
    println!(
        "  {} {}",
        style("›").cyan().bold(),
        style("Nothing to sort").bold()
    );
    println!(
        "  {}",
        style(format!(
            "{} is empty or already organized.",
            plan.source_root.display()
        ))
        .dim()
    );
}
