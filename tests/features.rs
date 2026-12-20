use chrono::{Local, TimeZone};
use foldersorter::config::Config;
use foldersorter::dates::DateSource;
use foldersorter::execute::{ExecutionOptions, execute_plan, execute_plan_with};
use foldersorter::journal::{Journal, undo_run};
use foldersorter::plan::{DuplicatePolicy, build_plan_with, files_identical, month_label};
use foldersorter::planfile::{plan_to_value, read_plan_file, write_plan_file};
use foldersorter::runner::execute_plan_and_journal;
use std::fs::{self, FileTimes, OpenOptions};
use std::path::Path;
use std::time::{Duration, SystemTime};
use tempfile::tempdir;

fn timestamp(year: i32, month: u32, day: u32) -> SystemTime {
    let date = Local
        .with_ymd_and_hms(year, month, day, 12, 0, 0)
        .single()
        .unwrap();
    SystemTime::UNIX_EPOCH + Duration::from_secs(date.timestamp() as u64)
}

fn set_mtime(path: &Path, year: i32, month: u32, day: u32) {
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_times(FileTimes::new().set_modified(timestamp(year, month, day)))
        .unwrap();
}

fn expected_month(year: i32, month: u32, day: u32) -> String {
    month_label(timestamp(year, month, day))
}

fn write(path: &Path, contents: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

fn write_jpeg_with_exif(path: &Path, timestamp: &str) {
    let text = format!("{timestamp}\0");
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM\x00\x2a\x00\x00\x00\x08");
    tiff.extend_from_slice(&[0x00, 0x01]);
    tiff.extend_from_slice(&[0x87, 0x69, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01]);
    tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x1a]);
    tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    tiff.extend_from_slice(&[0x00, 0x01]);
    tiff.extend_from_slice(&[0x90, 0x03, 0x00, 0x02, 0x00, 0x00, 0x00, 0x14]);
    tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x2c]);
    tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    tiff.extend_from_slice(text.as_bytes());

    let mut payload = Vec::new();
    payload.extend_from_slice(b"Exif\0\0");
    payload.extend_from_slice(&tiff);
    let length = (payload.len() + 2) as u16;

    let mut file = Vec::new();
    file.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE1]);
    file.extend_from_slice(&length.to_be_bytes());
    file.extend_from_slice(&payload);
    file.extend_from_slice(&[0xFF, 0xD9]);
    fs::write(path, file).unwrap();
}

#[test]
fn config_extensions_ignores_and_folder_classification_apply() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let config_dir = tempdir().unwrap();
    let config_path = config_dir.path().join("config.toml");
    fs::write(
        &config_path,
        r#"
ignore = [".git", "node_modules", "Thumbs.db", "*.tmp"]

[extensions]
foo = "Images"
"#,
    )
    .unwrap();
    let config = Config::load_from(&config_path).unwrap();
    let options = config.plan_options();

    let drawing = root.join("art.foo");
    write(&drawing, b"drawing");
    set_mtime(&drawing, 2024, 3, 10);

    let song = root.join("song.mp3");
    write(&song, b"song");
    set_mtime(&song, 2024, 3, 11);

    write(&root.join("skip.tmp"), b"tmp");
    write(&root.join("Thumbs.db"), b"thumbs");
    write(&root.join(".git").join("config"), b"git");
    write(&root.join("node_modules").join("pkg.js"), b"js");

    let assets = root.join("Assets");
    write(&assets.join("one.foo"), b"one");
    write(&assets.join("two.foo"), b"two");
    set_mtime(&assets.join("one.foo"), 2024, 3, 12);
    set_mtime(&assets.join("two.foo"), 2024, 3, 13);

    let plan = build_plan_with(root, root, &options).unwrap();
    assert_eq!(plan.moves.len(), 3);

    let find = |name: &str| {
        plan.moves
            .iter()
            .find(|m| m.source.file_name().unwrap() == name)
            .unwrap_or_else(|| panic!("missing move {name}"))
    };

    assert_eq!(
        find("art.foo")
            .destination
            .parent()
            .unwrap()
            .file_name()
            .unwrap(),
        "Images"
    );
    assert_eq!(
        find("song.mp3")
            .destination
            .parent()
            .unwrap()
            .file_name()
            .unwrap(),
        "Audio"
    );
    assert_eq!(
        find("Assets")
            .destination
            .parent()
            .unwrap()
            .file_name()
            .unwrap(),
        "Images Folder"
    );

    for skipped in [".git", "node_modules", "Thumbs.db", "skip.tmp"] {
        assert!(
            plan.moves
                .iter()
                .all(|m| m.source.file_name().unwrap() != skipped),
            "{skipped} should be ignored"
        );
    }
}

#[test]
fn duplicate_policies_rename_skip_and_dedupe() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let month = expected_month(2024, 3, 15);
    let existing = root.join(&month).join("Documents").join("report.pdf");
    write(&existing, b"same content");

    let incoming = root.join("report.pdf");
    write(&incoming, b"same content");
    set_mtime(&incoming, 2024, 3, 15);

    let rename_options = foldersorter::plan::PlanOptions::default();
    let rename_plan = build_plan_with(root, root, &rename_options).unwrap();
    assert_eq!(rename_plan.moves.len(), 1);
    assert_eq!(rename_plan.moves[0].final_name, "report (1).pdf");
    assert!(rename_plan.deduped.is_empty());
    assert!(rename_plan.skipped_duplicates.is_empty());

    let skip_options = foldersorter::plan::PlanOptions {
        duplicates: DuplicatePolicy::Skip,
        ..Default::default()
    };
    let skip_plan = build_plan_with(root, root, &skip_options).unwrap();
    assert!(skip_plan.moves.is_empty());
    assert_eq!(skip_plan.skipped_duplicates.len(), 1);
    assert_eq!(skip_plan.skipped_duplicates[0].source, incoming);
    assert_eq!(skip_plan.skipped_duplicates[0].existing, existing);
    let skip_report = execute_plan(&skip_plan);
    assert_eq!(skip_report.moved, 0);
    assert!(incoming.exists());
    assert_eq!(fs::read(&existing).unwrap(), b"same content");

    let dedupe_options = foldersorter::plan::PlanOptions {
        duplicates: DuplicatePolicy::Dedupe,
        ..Default::default()
    };
    let dedupe_plan = build_plan_with(root, root, &dedupe_options).unwrap();
    assert!(dedupe_plan.moves.is_empty());
    assert_eq!(dedupe_plan.deduped.len(), 1);
    assert_eq!(dedupe_plan.deduped[0].source, incoming);
    assert_eq!(dedupe_plan.deduped[0].existing, existing);

    let trash = dir.path().join("trash");
    let report = execute_plan_with(
        &dedupe_plan,
        &ExecutionOptions {
            trash_dir: Some(&trash),
        },
    );
    assert_eq!(report.deduped, 1);
    assert_eq!(report.moved, 0);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
    assert!(!incoming.exists());
    assert_eq!(fs::read(&existing).unwrap(), b"same content");
    let trashed = trash.join("report.pdf");
    assert_eq!(fs::read(&trashed).unwrap(), b"same content");
    assert!(report.completed.iter().any(|entry| entry.dedupe));
}

#[test]
fn dedupe_falls_back_to_rename_for_different_content_and_folders() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let month = expected_month(2024, 3, 15);

    let existing = root.join(&month).join("Documents").join("report.pdf");
    write(&existing, b"old content");
    let incoming = root.join("report.pdf");
    write(&incoming, b"new content");
    set_mtime(&incoming, 2024, 3, 15);

    let options = foldersorter::plan::PlanOptions {
        duplicates: DuplicatePolicy::Dedupe,
        ..Default::default()
    };
    let plan = build_plan_with(root, root, &options).unwrap();
    assert_eq!(plan.moves.len(), 1);
    assert_eq!(plan.moves[0].final_name, "report (1).pdf");
    assert!(plan.deduped.is_empty());

    let existing_folder = root.join(&month).join("Images Folder").join("Photos");
    write(&existing_folder.join("old.png"), b"old");
    let incoming_folder = root.join("Photos");
    write(&incoming_folder.join("old.png"), b"old");
    set_mtime(&incoming_folder.join("old.png"), 2024, 3, 15);

    let plan = build_plan_with(root, root, &options).unwrap();
    let folder_move = plan
        .moves
        .iter()
        .find(|m| m.source.file_name().unwrap() == "Photos")
        .expect("folder move");
    assert_eq!(folder_move.final_name, "Photos (1)");
    assert!(plan.deduped.iter().all(|d| d.source != incoming_folder));
}

#[test]
fn date_sources_cover_exif_and_created_times() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let photo = root.join("photo.jpg");
    write_jpeg_with_exif(&photo, "2023:07:15 10:30:00");
    set_mtime(&photo, 2024, 2, 1);

    let exif_options = foldersorter::plan::PlanOptions {
        date: DateSource::Exif,
        ..Default::default()
    };
    let plan = build_plan_with(root, root, &exif_options).unwrap();
    assert_eq!(plan.moves[0].month, "2023-07");

    let modified_options = foldersorter::plan::PlanOptions {
        date: DateSource::Modified,
        ..Default::default()
    };
    let plan = build_plan_with(root, root, &modified_options).unwrap();
    assert_eq!(plan.moves[0].month, expected_month(2024, 2, 1));

    let second = tempdir().unwrap();
    let root2 = second.path();
    let plain = root2.join("plain.txt");
    write(&plain, b"plain");
    set_mtime(&plain, 2024, 1, 5);
    let metadata = fs::metadata(&plain).unwrap();
    let expected = metadata
        .created()
        .ok()
        .unwrap_or_else(|| metadata.modified().unwrap());
    let created_options = foldersorter::plan::PlanOptions {
        date: DateSource::Created,
        ..Default::default()
    };
    let plan = build_plan_with(root2, root2, &created_options).unwrap();
    assert_eq!(plan.moves[0].month, month_label(expected));
}

#[test]
fn plan_file_roundtrip_apply_and_undo_restores_everything() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let report = root.join("report.pdf");
    write(&report, b"report");
    set_mtime(&report, 2024, 3, 15);

    write(&root.join("ProjectDocs").join("notes.docx"), b"notes");
    set_mtime(&root.join("ProjectDocs").join("notes.docx"), 2024, 3, 16);

    let existing_logo = root
        .join(expected_month(2024, 4, 12))
        .join("Images")
        .join("logo.png");
    write(&existing_logo, b"same logo");
    let incoming_logo = root.join("logo.png");
    write(&incoming_logo, b"same logo");
    set_mtime(&incoming_logo, 2024, 4, 12);

    let options = foldersorter::plan::PlanOptions {
        duplicates: DuplicatePolicy::Dedupe,
        ..Default::default()
    };
    let plan = build_plan_with(root, root, &options).unwrap();
    assert_eq!(plan.moves.len(), 2);
    assert_eq!(plan.deduped.len(), 1);

    let plan_path = dir.path().join("plan.json");
    write_plan_file(&plan, &plan_path).unwrap();
    let value = plan_to_value(&plan).unwrap();
    assert_eq!(value["schema_version"], 1);

    let loaded = read_plan_file(&plan_path).unwrap();
    assert_eq!(loaded.source_root, plan.source_root);
    assert_eq!(loaded.dest_root, plan.dest_root);
    assert_eq!(loaded.moves.len(), plan.moves.len());
    assert_eq!(loaded.moves[0].destination, plan.moves[0].destination);
    assert_eq!(loaded.moves[1].kind, plan.moves[1].kind);
    assert_eq!(loaded.deduped.len(), 1);
    assert_eq!(loaded.deduped[0].source, incoming_logo);

    let config_dir = dir.path().join("config");
    let journal_path = config_dir.join("journal.json");
    let result = execute_plan_and_journal(&loaded, &journal_path, &config_dir);
    assert_eq!(result.report.moved, 2);
    assert_eq!(result.report.deduped, 1);
    assert!(
        result.report.failures.is_empty(),
        "{:?}",
        result.report.failures
    );
    assert!(result.journal_error.is_none());
    let run_id = result.journal_run_id.expect("journal run id");

    assert!(!report.exists());
    assert!(!incoming_logo.exists());
    assert_eq!(fs::read(&existing_logo).unwrap(), b"same logo");
    assert!(
        config_dir
            .join("trash")
            .join(&run_id)
            .join("logo.png")
            .exists()
    );

    let journal = Journal::load(&journal_path).unwrap();
    assert_eq!(journal.runs.len(), 1);
    assert_eq!(journal.runs[0].entries.len(), 3);

    let dry = undo_run(&journal_path, Some("last"), true)
        .unwrap()
        .expect("dry undo report");
    assert!(dry.dry_run);
    assert_eq!(dry.restored, 3);
    assert!(dry.failures.is_empty());
    assert!(!report.exists());
    assert!(Journal::load(&journal_path).unwrap().runs[0].entries.len() == 3);

    let undone = undo_run(&journal_path, None, false)
        .unwrap()
        .expect("undo report");
    assert!(!undone.dry_run);
    assert_eq!(undone.restored, 3);
    assert_eq!(undone.remaining, 0);
    assert!(undone.failures.is_empty(), "{:?}", undone.failures);

    assert_eq!(fs::read(&report).unwrap(), b"report");
    assert!(root.join("ProjectDocs").join("notes.docx").exists());
    assert_eq!(fs::read(&incoming_logo).unwrap(), b"same logo");
    assert_eq!(fs::read(&existing_logo).unwrap(), b"same logo");
    assert!(!root.join(expected_month(2024, 3, 15)).exists());
    assert!(!config_dir.join("trash").join(&run_id).exists());
    assert!(Journal::load(&journal_path).unwrap().runs[0].undone);

    assert!(
        undo_run(&journal_path, Some("last"), false)
            .unwrap()
            .is_none()
    );
}

#[test]
fn undo_selects_numeric_runs_and_keeps_conflicted_entries() {
    let dir = tempdir().unwrap();
    let base = dir.path();
    let config_dir = base.join("config");
    let journal_path = config_dir.join("journal.json");

    let mut inbox_paths = Vec::new();
    for (name, file, content) in [
        ("inbox1", "a.txt", "a"),
        ("inbox2", "b.txt", "b"),
        ("inbox3", "c.txt", "c"),
    ] {
        let inbox = base.join(name);
        let item = inbox.join(file);
        write(&item, content.as_bytes());
        set_mtime(&item, 2024, 5, 1);
        let plan = build_plan_with(&inbox, &inbox, &Default::default()).unwrap();
        let result = execute_plan_and_journal(&plan, &journal_path, &config_dir);
        assert!(result.report.failures.is_empty());
        let moved = plan.moves[0].destination.clone();
        inbox_paths.push((inbox, file.to_string(), moved, content.to_string()));
    }

    let undo_second = undo_run(&journal_path, Some("2"), false).unwrap().unwrap();
    assert_eq!(undo_second.remaining, 0);
    assert!(inbox_paths[1].0.join(&inbox_paths[1].1).exists());
    assert!(!inbox_paths[0].0.join(&inbox_paths[0].1).exists());
    assert!(!inbox_paths[2].0.join(&inbox_paths[2].1).exists());

    let conflicting_original = inbox_paths[2].0.join(&inbox_paths[2].1);
    write(&conflicting_original, b"blocker");
    let failed = undo_run(&journal_path, Some("last"), false)
        .unwrap()
        .unwrap();
    assert_eq!(failed.restored, 0);
    assert_eq!(failed.remaining, 1);
    assert_eq!(failed.failures.len(), 1);
    assert!(failed.failures[0].1.contains("occupied"));
    let journal = Journal::load(&journal_path).unwrap();
    let last_run = journal.runs.iter().rev().find(|run| !run.undone).unwrap();
    assert_eq!(last_run.entries.len(), 1);

    fs::remove_file(&conflicting_original).unwrap();
    let retried = undo_run(&journal_path, Some("last"), false)
        .unwrap()
        .unwrap();
    assert_eq!(retried.restored, 1);
    assert_eq!(retried.remaining, 0);
    assert_eq!(fs::read(&conflicting_original).unwrap(), b"c");

    let undo_first = undo_run(&journal_path, Some("1"), false).unwrap().unwrap();
    assert_eq!(undo_first.restored, 1);
    assert_eq!(
        fs::read(inbox_paths[0].0.join(&inbox_paths[0].1)).unwrap(),
        b"a"
    );
    assert!(undo_run(&journal_path, None, false).unwrap().is_none());
    assert!(files_identical(
        &inbox_paths[0].0.join(&inbox_paths[0].1),
        &inbox_paths[0].0.join(&inbox_paths[0].1)
    ));
}

#[test]
fn execute_does_not_overwrite_existing_destination() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let source = root.join("notes.txt");
    write(&source, b"source");
    set_mtime(&source, 2024, 6, 1);

    let plan = build_plan_with(root, root, &Default::default()).unwrap();
    let destination = plan.moves[0].destination.clone();
    write(&destination, b"competitor");

    let report = execute_plan(&plan);
    assert_eq!(report.moved, 0);
    assert_eq!(report.failures.len(), 1);
    assert!(report.failures[0].1.contains("already exists"));
    assert_eq!(fs::read(&destination).unwrap(), b"competitor");
    assert_eq!(fs::read(&source).unwrap(), b"source");
}
