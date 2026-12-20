use crate::config::matches_ignore;
use crate::dates::{DateSource, file_date};
use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Documents,
    Images,
    Videos,
    Audio,
    SetupFiles,
    Apps,
    Archives,
    Code,
    Other,
}

pub const CATEGORY_COUNT: usize = 9;

impl Category {
    pub fn index(self) -> usize {
        match self {
            Category::Documents => 0,
            Category::Images => 1,
            Category::Videos => 2,
            Category::Audio => 3,
            Category::SetupFiles => 4,
            Category::Apps => 5,
            Category::Archives => 6,
            Category::Code => 7,
            Category::Other => 8,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Category::Documents,
            1 => Category::Images,
            2 => Category::Videos,
            3 => Category::Audio,
            4 => Category::SetupFiles,
            5 => Category::Apps,
            6 => Category::Archives,
            7 => Category::Code,
            _ => Category::Other,
        }
    }

    pub fn file_dir(self) -> &'static str {
        match self {
            Category::Documents => "Documents",
            Category::Images => "Images",
            Category::Videos => "Videos",
            Category::Audio => "Audio",
            Category::SetupFiles => "Setup Files",
            Category::Apps => "Apps",
            Category::Archives => "Archives",
            Category::Code => "Code",
            Category::Other => "Other",
        }
    }

    pub fn folder_dir(self) -> &'static str {
        match self {
            Category::Documents => "Documents Folder",
            Category::Images => "Images Folder",
            Category::Videos => "Videos Folder",
            Category::Audio => "Audio Folder",
            Category::SetupFiles => "Setup Files Folder",
            Category::Apps => "Apps Folder",
            Category::Archives => "Archives Folder",
            Category::Code => "Code Folder",
            Category::Other => "Other Folder",
        }
    }

    pub fn rank(self) -> u8 {
        self.index() as u8
    }

    pub fn from_name(value: &str) -> Option<Self> {
        let normalized = value.trim().to_lowercase().replace([' ', '-', '_'], "");
        match normalized.as_str() {
            "documents" | "document" | "docs" => Some(Category::Documents),
            "images" | "image" => Some(Category::Images),
            "videos" | "video" => Some(Category::Videos),
            "audio" => Some(Category::Audio),
            "setupfiles" | "setup" | "installers" | "installer" => Some(Category::SetupFiles),
            "apps" | "app" | "applications" => Some(Category::Apps),
            "archives" | "archive" => Some(Category::Archives),
            "code" => Some(Category::Code),
            "other" | "misc" => Some(Category::Other),
            _ => None,
        }
    }
}

pub const KNOWN_DIR_LABELS: &[&str] = &[
    "Documents",
    "Images",
    "Videos",
    "Audio",
    "Setup Files",
    "Apps",
    "Archives",
    "Code",
    "Other",
    "Documents Folder",
    "Images Folder",
    "Videos Folder",
    "Audio Folder",
    "Setup Files Folder",
    "Apps Folder",
    "Archives Folder",
    "Code Folder",
    "Other Folder",
    "Mixed Folder",
    "Empty Folder",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderKind {
    Single(Category),
    Mixed,
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File(Category),
    Folder(FolderKind),
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::File(category) => category.file_dir(),
            Kind::Folder(FolderKind::Single(category)) => category.folder_dir(),
            Kind::Folder(FolderKind::Mixed) => "Mixed Folder",
            Kind::Folder(FolderKind::Empty) => "Empty Folder",
        }
    }

    pub fn order(self) -> (u8, u8) {
        match self {
            Kind::File(category) => (0, category.rank()),
            Kind::Folder(FolderKind::Single(category)) => (1, category.rank()),
            Kind::Folder(FolderKind::Mixed) => (2, 0),
            Kind::Folder(FolderKind::Empty) => (2, 1),
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        for category in [
            Category::Documents,
            Category::Images,
            Category::Videos,
            Category::Audio,
            Category::SetupFiles,
            Category::Apps,
            Category::Archives,
            Category::Code,
            Category::Other,
        ] {
            if label == category.file_dir() {
                return Some(Kind::File(category));
            }
            if label == category.folder_dir() {
                return Some(Kind::Folder(FolderKind::Single(category)));
            }
        }
        match label {
            "Mixed Folder" => Some(Kind::Folder(FolderKind::Mixed)),
            "Empty Folder" => Some(Kind::Folder(FolderKind::Empty)),
            _ => None,
        }
    }
}

pub fn classify_file_name(name: &str) -> Category {
    classify_file_name_with(name, &HashMap::new())
}

pub fn classify_file_name_with(name: &str, custom: &HashMap<String, Category>) -> Category {
    // Extension matching is case-insensitive; lowercase only the extension
    // instead of allocating a lowercased copy of the whole file name.
    let extension = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if let Some(category) = custom.get(&extension) {
        return *category;
    }

    match extension.as_str() {
        "pdf" | "doc" | "docx" | "txt" | "rtf" | "odt" | "ods" | "odp" | "xls" | "xlsx" | "csv"
        | "ppt" | "pptx" | "md" | "markdown" | "epub" | "mobi" | "pages" | "numbers" | "key" => {
            Category::Documents
        }

        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "heic"
        | "heif" | "avif" | "ico" | "psd" | "ai" | "raw" | "cr2" | "nef" | "dng" => {
            Category::Images
        }

        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp"
        | "mts" | "m2ts" => Category::Videos,

        "mp3" | "wav" | "flac" | "aac" | "ogg" | "oga" | "m4a" | "wma" | "opus" | "aiff"
        | "mid" | "midi" => Category::Audio,

        "msi" | "msix" | "msixbundle" | "appx" | "appxbundle" | "appinstaller" | "deb" | "rpm"
        | "pkg" | "dmg" | "snap" | "flatpak" | "flatpakref" => Category::SetupFiles,

        "exe" => {
            if is_setup_name(name) {
                Category::SetupFiles
            } else {
                Category::Apps
            }
        }

        "appref-ms" | "appimage" | "apk" => Category::Apps,

        "dll" | "ocx" | "sys" | "drv" | "so" => Category::Apps,

        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "cab" | "lz4" => {
            Category::Archives
        }

        "rs" | "py" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "java" | "kt" | "swift"
        | "c" | "cpp" | "cc" | "cxx" | "h" | "hpp" | "cs" | "go" | "rb" | "php" | "html"
        | "htm" | "css" | "scss" | "sass" | "less" | "sh" | "bash" | "ps1" | "bat" | "cmd"
        | "sql" | "yaml" | "yml" | "toml" | "xml" | "json" | "jsonc" | "ini" | "cfg" | "conf" => {
            Category::Code
        }

        _ => Category::Other,
    }
}

fn is_setup_name(name: &str) -> bool {
    contains_ignore_ascii_case(name, "setup") || contains_ignore_ascii_case(name, "install")
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    haystack
        .as_bytes()
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
}

fn is_executable_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("exe")
                || extension.eq_ignore_ascii_case("appref-ms")
                || extension.eq_ignore_ascii_case("appimage")
        })
}

#[cfg(unix)]
fn is_executable_metadata(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable_metadata(_metadata: &fs::Metadata) -> bool {
    false
}

pub fn classify_folder(path: &Path) -> FolderKind {
    classify_folder_with(path, &HashMap::new())
}

pub fn classify_folder_with(path: &Path, custom: &HashMap<String, Category>) -> FolderKind {
    scan_folder(
        path,
        &ScanOptions {
            custom,
            ignore: &[],
            date: None,
        },
    )
    .kind
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SpaceSummary {
    pub bytes: [u64; CATEGORY_COUNT],
    pub files: [usize; CATEGORY_COUNT],
}

impl SpaceSummary {
    pub fn total_bytes(&self) -> u64 {
        self.bytes.iter().sum()
    }

    pub fn total_files(&self) -> usize {
        self.files.iter().sum()
    }

    pub fn categories(&self) -> impl Iterator<Item = (Category, u64, usize)> + '_ {
        (0..CATEGORY_COUNT)
            .filter(move |&index| self.files[index] > 0)
            .map(move |index| {
                (
                    Category::from_index(index),
                    self.bytes[index],
                    self.files[index],
                )
            })
    }
}

#[derive(Debug, Clone)]
pub struct FolderScan {
    pub kind: FolderKind,
    pub latest: Option<SystemTime>,
    pub space: SpaceSummary,
}

pub struct ScanOptions<'a> {
    pub custom: &'a HashMap<String, Category>,
    pub ignore: &'a [String],
    pub date: Option<DateSource>,
}

/// Walks a folder once, collecting its classification, latest content date and
/// per-category space usage. Ignored names are skipped at every depth.
pub fn scan_folder(path: &Path, options: &ScanOptions<'_>) -> FolderScan {
    let mut counts = [0usize; CATEGORY_COUNT];
    let mut space = SpaceSummary::default();
    let mut latest: Option<SystemTime> = None;
    let mut direct_has_setup = false;
    let mut direct_has_app = false;
    let mut stack: Vec<(PathBuf, bool)> = vec![(path.to_path_buf(), true)];

    while let Some((dir, is_root)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            if matches_ignore_os(&name, options.ignore) {
                continue;
            }
            if file_type.is_dir() {
                stack.push((entry.path(), false));
                continue;
            }
            if !file_type.is_file() {
                continue;
            }

            let name = name.to_string_lossy();
            let metadata = entry.metadata().ok();
            let category = classify_file_name_with(&name, options.custom);
            let executable = if matches!(category, Category::Apps | Category::Other) {
                is_executable_name(&name) || metadata.as_ref().is_some_and(is_executable_metadata)
            } else {
                false
            };
            let category = if category == Category::Other && executable {
                Category::Apps
            } else {
                category
            };

            let index = category.index();
            counts[index] += 1;
            space.files[index] += 1;
            if let Some(metadata) = &metadata {
                space.bytes[index] += metadata.len();
            }
            if is_root {
                if category == Category::SetupFiles {
                    direct_has_setup = true;
                }
                if category == Category::Apps && executable {
                    direct_has_app = true;
                }
            }
            if let Some(source) = options.date {
                let stamp = file_date(&entry.path(), metadata.as_ref(), source);
                latest = Some(match latest {
                    Some(current) => current.max(stamp),
                    None => stamp,
                });
            }
        }
    }

    if options.date.is_some() && latest.is_none() {
        latest = fs::metadata(path)
            .ok()
            .and_then(|metadata| match options.date {
                Some(DateSource::Created) => {
                    metadata.created().ok().or_else(|| metadata.modified().ok())
                }
                _ => metadata.modified().ok(),
            });
    }

    FolderScan {
        kind: folder_kind(&counts, direct_has_setup, direct_has_app),
        latest,
        space,
    }
}

fn matches_ignore_os(name: &OsStr, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return false;
    }
    match name.to_str() {
        Some(name) => matches_ignore(name, patterns),
        None => matches_ignore(&name.to_string_lossy(), patterns),
    }
}

fn folder_kind(
    counts: &[usize; CATEGORY_COUNT],
    direct_has_setup: bool,
    direct_has_app: bool,
) -> FolderKind {
    if direct_has_setup {
        return FolderKind::Single(Category::SetupFiles);
    }
    if direct_has_app {
        return FolderKind::Single(Category::Apps);
    }

    let total: usize = counts.iter().sum();
    if total == 0 {
        return FolderKind::Empty;
    }

    let mut best_index = 0usize;
    let mut best_count = 0usize;
    for (index, &count) in counts.iter().enumerate() {
        if count > best_count {
            best_index = index;
            best_count = count;
        }
    }

    if best_count * 5 >= total * 4 {
        FolderKind::Single(Category::from_index(best_index))
    } else {
        FolderKind::Mixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn classifies_files_by_extension_and_name() {
        assert_eq!(classify_file_name("report.pdf"), Category::Documents);
        assert_eq!(classify_file_name("notes.TXT"), Category::Documents);
        assert_eq!(classify_file_name("photo.PNG"), Category::Images);
        assert_eq!(classify_file_name("clip.mp4"), Category::Videos);
        assert_eq!(classify_file_name("song.flac"), Category::Audio);
        assert_eq!(classify_file_name("package.msi"), Category::SetupFiles);
        assert_eq!(classify_file_name("app-setup.exe"), Category::SetupFiles);
        assert_eq!(classify_file_name("Installer_v2.EXE"), Category::SetupFiles);
        assert_eq!(
            classify_file_name("app_1.2.3_amd64.deb"),
            Category::SetupFiles
        );
        assert_eq!(classify_file_name("tool-1.2.rpm"), Category::SetupFiles);
        assert_eq!(classify_file_name("Installer.pkg"), Category::SetupFiles);
        assert_eq!(classify_file_name("disk-image.dmg"), Category::SetupFiles);
        assert_eq!(
            classify_file_name("foldersorter_0.1.0_amd64.snap"),
            Category::SetupFiles
        );
        assert_eq!(classify_file_name("app.flatpakref"), Category::SetupFiles);
        assert_eq!(classify_file_name("tool.exe"), Category::Apps);
        assert_eq!(classify_file_name("tool-x86_64.AppImage"), Category::Apps);
        assert_eq!(classify_file_name("app.apk"), Category::Apps);
        assert_eq!(classify_file_name("libfoo.so"), Category::Apps);
        assert_eq!(classify_file_name("backup.zip"), Category::Archives);
        assert_eq!(classify_file_name("main.rs"), Category::Code);
        assert_eq!(classify_file_name("App.swift"), Category::Code);
        assert_eq!(classify_file_name("weird.xyz"), Category::Other);
        assert_eq!(classify_file_name("Makefile"), Category::Other);
    }

    #[cfg(unix)]
    #[test]
    fn treats_executable_files_without_extension_as_apps() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().unwrap();
        let app = dir.path().join("tool");
        fs::create_dir(&app).unwrap();
        let binary = app.join("server");
        fs::write(&binary, b"#!/bin/sh\n").unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(app.join("config.ini"), b"x").unwrap();

        assert_eq!(classify_folder(&app), FolderKind::Single(Category::Apps));
    }

    #[test]
    fn classifies_folders_by_contents() {
        let dir = tempdir().unwrap();

        let docs = dir.path().join("docs");
        fs::create_dir(&docs).unwrap();
        for i in 0..9 {
            fs::write(docs.join(format!("doc{i}.docx")), b"x").unwrap();
        }
        fs::write(docs.join("picture.png"), b"x").unwrap();
        assert_eq!(
            classify_folder(&docs),
            FolderKind::Single(Category::Documents)
        );

        let mixed = dir.path().join("mixed");
        fs::create_dir(&mixed).unwrap();
        fs::write(mixed.join("a.pdf"), b"x").unwrap();
        fs::write(mixed.join("b.png"), b"x").unwrap();
        assert_eq!(classify_folder(&mixed), FolderKind::Mixed);

        let empty = dir.path().join("empty");
        fs::create_dir_all(empty.join("nested")).unwrap();
        assert_eq!(classify_folder(&empty), FolderKind::Empty);

        let app = dir.path().join("tiny-app");
        fs::create_dir(&app).unwrap();
        fs::write(app.join("game.exe"), b"x").unwrap();
        fs::write(app.join("lib.dll"), b"x").unwrap();
        fs::write(app.join("readme.txt"), b"x").unwrap();
        assert_eq!(classify_folder(&app), FolderKind::Single(Category::Apps));

        let setup = dir.path().join("installer");
        fs::create_dir(&setup).unwrap();
        fs::write(setup.join("thing-setup.exe"), b"x").unwrap();
        fs::write(setup.join("readme.txt"), b"x").unwrap();
        assert_eq!(
            classify_folder(&setup),
            FolderKind::Single(Category::SetupFiles)
        );
    }

    #[test]
    fn scan_collects_space_and_skips_ignored_names_at_every_depth() {
        use crate::dates::DateSource;

        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(root.join("keep.pdf"), b"1234").unwrap();
        fs::write(root.join("node_modules").join("dep.js"), b"xxxxx").unwrap();
        fs::write(root.join("nested").join("skip.tmp"), b"xx").unwrap();
        fs::write(root.join("nested").join("pic.png"), b"abc").unwrap();

        let ignore = vec!["node_modules".to_string(), "*.tmp".to_string()];
        let scan = scan_folder(
            &root,
            &ScanOptions {
                custom: &HashMap::new(),
                ignore: &ignore,
                date: Some(DateSource::Modified),
            },
        );

        assert_eq!(scan.space.total_files(), 2);
        assert_eq!(scan.space.total_bytes(), 7);
        assert_eq!(scan.space.bytes[Category::Documents.index()], 4);
        assert_eq!(scan.space.bytes[Category::Images.index()], 3);
        assert!(scan.latest.is_some());
    }

    #[test]
    fn kind_labels_follow_file_vs_folder() {
        assert_eq!(Kind::File(Category::Documents).label(), "Documents");
        assert_eq!(
            Kind::Folder(FolderKind::Single(Category::Documents)).label(),
            "Documents Folder"
        );
        assert_eq!(Kind::Folder(FolderKind::Mixed).label(), "Mixed Folder");
        assert_eq!(Kind::Folder(FolderKind::Empty).label(), "Empty Folder");
    }
}
