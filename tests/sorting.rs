use chrono::{Local, TimeZone};
use foldersorter::classify::{Category, FolderKind, Kind};
use foldersorter::execute::execute_plan;
use foldersorter::plan::{build_plan, is_month_label, month_label};
#[cfg(feature = "cli")]
use foldersorter::tree::{render_plan_tree, summary_counts};
use std::fs::{self, FileTimes};
use std::path::{Path, PathBuf};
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
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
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

#[test]
fn month_label_detection() {
    assert!(is_month_label("2024-03"));
    assert!(is_month_label("2026-12"));
    assert!(!is_month_label("2024-13"));
    assert!(!is_month_label("2024-00"));
    assert!(!is_month_label("2024-3"));
    assert!(!is_month_label("abcd-03"));
    assert!(!is_month_label("2024-03-01"));
}

#[test]
fn sorts_in_place_then_second_run_is_noop() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let report = root.join("report.pdf");
    write(&report, b"report");
    set_mtime(&report, 2024, 3, 15);

    let photo = root.join("photo.png");
    write(&photo, b"photo");
    set_mtime(&photo, 2025, 1, 10);

    let installer = root.join("app-setup.exe");
    write(&installer, b"setup");
    set_mtime(&installer, 2024, 3, 20);

    let project = root.join("MyProject");
    write(&project.join("docs").join("a.docx"), b"a");
    write(&project.join("docs").join("b.docx"), b"b");
    write(&project.join("nested").join("c.docx"), b"c");
    set_mtime(&project.join("docs").join("a.docx"), 2024, 3, 5);
    set_mtime(&project.join("docs").join("b.docx"), 2024, 3, 6);
    set_mtime(&project.join("nested").join("c.docx"), 2024, 3, 7);

    let mixed = root.join("MixedStuff");
    write(&mixed.join("letter.pdf"), b"letter");
    write(&mixed.join("pic.jpg"), b"pic");
    set_mtime(&mixed.join("letter.pdf"), 2024, 5, 2);
    set_mtime(&mixed.join("pic.jpg"), 2024, 5, 3);

    let empty = root.join("EmptyFolder");
    fs::create_dir_all(empty.join("sub")).unwrap();
    let empty_month = month_label(fs::metadata(&empty).unwrap().modified().unwrap());

    let plan = build_plan(root, root).unwrap();
    assert_eq!(plan.moves.len(), 6);

    let dest_for = |name: &str| -> PathBuf {
        plan.moves
            .iter()
            .find(|m| m.source.file_name().unwrap() == name)
            .unwrap()
            .destination
            .clone()
    };

    assert_eq!(
        dest_for("report.pdf"),
        root.join(expected_month(2024, 3, 15))
            .join("Documents")
            .join("report.pdf")
    );
    assert_eq!(
        dest_for("photo.png"),
        root.join(expected_month(2025, 1, 10))
            .join("Images")
            .join("photo.png")
    );
    assert_eq!(
        dest_for("app-setup.exe"),
        root.join(expected_month(2024, 3, 20))
            .join("Setup Files")
            .join("app-setup.exe")
    );
    assert_eq!(
        dest_for("MyProject"),
        root.join(expected_month(2024, 3, 5))
            .join("Documents Folder")
            .join("MyProject")
    );
    assert_eq!(
        dest_for("MixedStuff"),
        root.join(expected_month(2024, 5, 2))
            .join("Mixed Folder")
            .join("MixedStuff")
    );
    assert_eq!(
        dest_for("EmptyFolder"),
        root.join(&empty_month)
            .join("Empty Folder")
            .join("EmptyFolder")
    );

    let report = execute_plan(&plan);
    assert_eq!(report.moved, 6);
    assert!(report.failures.is_empty(), "{:?}", report.failures);

    assert!(!root.join("report.pdf").exists());
    assert_eq!(
        fs::read(
            root.join(expected_month(2024, 3, 15))
                .join("Documents")
                .join("report.pdf")
        )
        .unwrap(),
        b"report"
    );
    let moved_project = root
        .join(expected_month(2024, 3, 5))
        .join("Documents Folder")
        .join("MyProject");
    assert_eq!(
        fs::read(moved_project.join("nested").join("c.docx")).unwrap(),
        b"c"
    );

    let second = build_plan(root, root).unwrap();
    assert!(second.moves.is_empty());
}

#[test]
fn renames_on_conflict_with_existing_file_and_folder() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let incoming = root.join("report.pdf");
    write(&incoming, b"new report");
    set_mtime(&incoming, 2024, 3, 15);
    let month = expected_month(2024, 3, 15);

    let existing = root.join(&month).join("Documents").join("report.pdf");
    write(&existing, b"old report");

    let incoming_folder = root.join("Photos");
    write(&incoming_folder.join("a.png"), b"a");
    set_mtime(&incoming_folder.join("a.png"), 2024, 3, 16);

    let existing_folder = root.join(&month).join("Images Folder").join("Photos");
    write(&existing_folder.join("old.png"), b"old");

    let plan = build_plan(root, root).unwrap();
    let dest_for = |name: &str| -> PathBuf {
        plan.moves
            .iter()
            .find(|m| m.source.file_name().unwrap() == name)
            .unwrap()
            .destination
            .clone()
    };

    assert_eq!(
        dest_for("report.pdf"),
        root.join(&month).join("Documents").join("report (1).pdf")
    );
    assert_eq!(
        dest_for("Photos"),
        root.join(&month).join("Images Folder").join("Photos (1)")
    );

    let report = execute_plan(&plan);
    assert_eq!(report.moved, 2);
    assert!(report.failures.is_empty());
    assert_eq!(fs::read(&existing).unwrap(), b"old report");
    assert_eq!(
        fs::read(root.join(&month).join("Documents").join("report (1).pdf")).unwrap(),
        b"new report"
    );
}

#[test]
fn sorts_into_separate_destination_and_skips_dest_folder() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("inbox");
    let dest = source.join("Sorted");

    let doc = source.join("note.txt");
    write(&doc, b"note");
    set_mtime(&doc, 2024, 6, 1);

    write(&dest.join("keep.txt"), b"keep");

    let plan = build_plan(&source, &dest).unwrap();
    assert_eq!(plan.moves.len(), 1);
    assert_eq!(plan.moves[0].source.file_name().unwrap(), "note.txt");
    assert_eq!(
        plan.moves[0].destination,
        dest.join(expected_month(2024, 6, 1))
            .join("Documents")
            .join("note.txt")
    );

    let report = execute_plan(&plan);
    assert_eq!(report.moved, 1);
    assert!(report.failures.is_empty());
    assert_eq!(fs::read(dest.join("keep.txt")).unwrap(), b"keep");
    assert!(!doc.exists());
    assert!(
        dest.join(expected_month(2024, 6, 1))
            .join("Documents")
            .join("note.txt")
            .exists()
    );
}

#[test]
fn rejects_destination_nested_inside_source_subfolder() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("inbox");
    let dest = source.join("a").join("b");
    fs::create_dir_all(&source).unwrap();

    let error = build_plan(&source, &dest).unwrap_err();
    assert!(error.to_string().contains("must not be nested"));
}

#[cfg(feature = "cli")]
#[test]
fn renders_tree_and_summary_in_order() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let doc = root.join("report.pdf");
    write(&doc, b"x");
    set_mtime(&doc, 2024, 3, 15);

    let setup = root.join("app-setup.exe");
    write(&setup, b"x");
    set_mtime(&setup, 2024, 3, 20);

    let photo = root.join("photo.png");
    write(&photo, b"x");
    set_mtime(&photo, 2025, 1, 10);

    let plan = build_plan(root, root).unwrap();

    let tree = render_plan_tree(&plan);
    let month_a = expected_month(2024, 3, 15);
    let month_b = expected_month(2025, 1, 10);
    let expected_tree = [
        format!("{}/", root.file_name().unwrap().to_string_lossy()),
        format!("├── {month_a}/"),
        "│   ├── Documents/".to_string(),
        "│   │   └── report.pdf".to_string(),
        "│   └── Setup Files/".to_string(),
        "│       └── app-setup.exe".to_string(),
        format!("└── {month_b}/"),
        "    └── Images/".to_string(),
        "        └── photo.png".to_string(),
    ]
    .join("\n")
        + "\n";
    assert_eq!(console::strip_ansi_codes(&tree), expected_tree);

    let counts = summary_counts(&plan);
    assert_eq!(
        counts,
        vec![
            ("Documents".to_string(), 1),
            ("Images".to_string(), 1),
            ("Setup Files".to_string(), 1),
        ]
    );

    assert_eq!(
        plan.moves
            .iter()
            .find(|m| m.final_name == "report.pdf")
            .unwrap()
            .kind,
        Kind::File(Category::Documents)
    );
}

#[test]
fn mac_app_bundles_are_sorted_as_apps() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let bundle = root.join("Notes.app");
    write(&bundle.join("Contents").join("Info.plist"), b"plist");
    write(&bundle.join("Contents").join("MacOS").join("Notes"), b"bin");

    let plan = build_plan(root, root).unwrap();
    let entry = plan
        .moves
        .iter()
        .find(|m| m.source.file_name().unwrap() == "Notes.app")
        .unwrap();

    assert_eq!(entry.kind, Kind::File(Category::Apps));
    assert_eq!(
        entry.destination.parent().unwrap().file_name().unwrap(),
        "Apps"
    );
    assert_eq!(entry.final_name, "Notes.app");
}

#[test]
fn folder_with_setup_and_shared_kind_is_classified() {
    let dir = tempdir().unwrap();
    let folder = dir.path().join("Toolkit");
    write(&folder.join("tool.exe"), b"exe");
    write(&folder.join("lib.dll"), b"dll");
    write(&folder.join("readme.md"), b"md");

    let plan = build_plan(dir.path(), dir.path()).unwrap();
    let entry = plan
        .moves
        .iter()
        .find(|m| m.source.file_name().unwrap() == "Toolkit")
        .unwrap();
    assert_eq!(entry.kind, Kind::Folder(FolderKind::Single(Category::Apps)));
}
