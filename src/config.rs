use crate::classify::Category;
use crate::dates::DateSource;
use crate::plan::{DuplicatePolicy, PlanOptions};
use anyhow::{Context, Result, anyhow, bail};
use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_IGNORE: &[&str] = &[
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "target",
];

pub fn default_ignore_patterns() -> Vec<String> {
    DEFAULT_IGNORE
        .iter()
        .map(|pattern| pattern.to_string())
        .collect()
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct ConfigFile {
    #[serde(default)]
    extensions: HashMap<String, String>,
    #[serde(default)]
    ignore: Vec<String>,
    #[serde(default)]
    ignore_defaults: Option<bool>,
    #[serde(default)]
    defaults: DefaultsFile,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct DefaultsFile {
    date: Option<String>,
    duplicates: Option<String>,
    show_tree: Option<bool>,
    dry_run: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ConfigDefaults {
    pub date: DateSource,
    pub duplicates: DuplicatePolicy,
    pub show_tree: bool,
    pub dry_run: bool,
}

impl Default for ConfigDefaults {
    fn default() -> Self {
        Self {
            date: DateSource::Modified,
            duplicates: DuplicatePolicy::Rename,
            show_tree: false,
            dry_run: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub extensions: HashMap<String, Category>,
    pub ignore: Vec<String>,
    pub ignore_defaults: bool,
    pub defaults: ConfigDefaults,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            extensions: HashMap::new(),
            ignore: default_ignore_patterns(),
            ignore_defaults: true,
            defaults: ConfigDefaults::default(),
        }
    }
}

impl Config {
    pub fn load_default() -> Result<Self> {
        Self::load_from(&config_path())
    }

    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read config {}", path.display()))?;
        let file: ConfigFile = toml::from_str(&text)
            .with_context(|| format!("failed to parse config {}", path.display()))?;

        let mut extensions = HashMap::new();
        for (extension, category_name) in &file.extensions {
            let normalized = extension.trim().trim_start_matches('.').to_lowercase();
            if normalized.is_empty() {
                bail!("config {}: extension keys cannot be empty", path.display());
            }
            let category = Category::from_name(category_name).ok_or_else(|| {
                anyhow!(
                    "config {}: unknown category '{}' for extension '{}' (use Documents, Images, Videos, Audio, Setup Files, Apps, Archives, Code, or Other)",
                    path.display(),
                    category_name,
                    extension
                )
            })?;
            extensions.insert(normalized, category);
        }

        let ignore_defaults = file.ignore_defaults.unwrap_or(true);
        let mut ignore = if ignore_defaults {
            default_ignore_patterns()
        } else {
            Vec::new()
        };
        ignore.extend(
            file.ignore
                .iter()
                .map(|pattern| pattern.trim().to_lowercase())
                .filter(|pattern| !pattern.is_empty()),
        );
        let mut unique = Vec::with_capacity(ignore.len());
        for pattern in ignore {
            if !unique.contains(&pattern) {
                unique.push(pattern);
            }
        }
        let ignore = unique;

        let date = match file.defaults.date.as_deref() {
            None => DateSource::Modified,
            Some(value) => DateSource::from_config(value).ok_or_else(|| {
                anyhow!(
                    "config {}: unknown date source '{}' (use modified, created, or exif)",
                    path.display(),
                    value
                )
            })?,
        };
        let duplicates = match file.defaults.duplicates.as_deref() {
            None => DuplicatePolicy::Rename,
            Some(value) => DuplicatePolicy::from_config(value).ok_or_else(|| {
                anyhow!(
                    "config {}: unknown duplicates policy '{}' (use rename, skip, or dedupe)",
                    path.display(),
                    value
                )
            })?,
        };

        Ok(Self {
            extensions,
            ignore,
            ignore_defaults,
            defaults: ConfigDefaults {
                date,
                duplicates,
                show_tree: file.defaults.show_tree.unwrap_or(false),
                dry_run: file.defaults.dry_run.unwrap_or(false),
            },
        })
    }

    pub fn plan_options(&self) -> PlanOptions {
        PlanOptions {
            extensions: self.extensions.clone(),
            ignore: self.ignore.clone(),
            date: self.defaults.date,
            duplicates: self.defaults.duplicates,
        }
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(value) = env::var_os("FOLDERSORTER_CONFIG_DIR")
        && !value.is_empty()
    {
        return PathBuf::from(value);
    }
    home_dir().join(".config").join("foldersorter")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn journal_path() -> PathBuf {
    config_dir().join("journal.json")
}

fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn matches_ignore(name: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        if pattern.contains(['*', '?']) {
            wildcard_match_by(pattern, name, |pattern, text| {
                pattern.eq_ignore_ascii_case(&text)
            })
        } else {
            // Fast path for literal patterns (most of the built-in set):
            // no allocation at all.
            pattern.eq_ignore_ascii_case(name)
        }
    })
}

pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    wildcard_match_by(pattern, text, |pattern, text| pattern == text)
}

fn wildcard_match_by(pattern: &str, text: &str, eq: impl Fn(char, char) -> bool) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<usize> = None;
    let mut star_match = 0usize;

    while ti < text.len() {
        if pi < pattern.len() && (pattern[pi] == '?' || eq(pattern[pi], text[ti])) {
            pi += 1;
            ti += 1;
        } else if pi < pattern.len() && pattern[pi] == '*' {
            star = Some(pi);
            star_match = ti;
            pi += 1;
        } else if let Some(star_index) = star {
            pi = star_index + 1;
            star_match += 1;
            ti = star_match;
        } else {
            return false;
        }
    }

    while pi < pattern.len() && pattern[pi] == '*' {
        pi += 1;
    }
    pi == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn wildcard_matching() {
        assert!(wildcard_match("*.tmp", "file.tmp"));
        assert!(wildcard_match("node_modules", "node_modules"));
        assert!(wildcard_match("thumbs.?b", "thumbs.db"));
        assert!(!wildcard_match("*.tmp", "file.txt"));
        assert!(!wildcard_match("node_*", "modules"));
        assert!(wildcard_match("*", "anything"));
        assert!(wildcard_match("a*b", "ab"));
    }

    #[test]
    fn loads_config_with_defaults_and_mappings() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(
            &path,
            r#"
ignore = [".git", "node_modules", "*.tmp"]

[extensions]
drawing = "Images"
".foo" = "Code"

[defaults]
date = "exif"
duplicates = "skip"
show_tree = true
dry_run = true
"#,
        )
        .unwrap();

        let config = Config::load_from(&path).unwrap();
        assert_eq!(config.extensions.get("drawing"), Some(&Category::Images));
        assert_eq!(config.extensions.get("foo"), Some(&Category::Code));
        assert!(config.ignore_defaults);
        for pattern in DEFAULT_IGNORE {
            assert!(config.ignore.iter().any(|item| item == pattern));
        }
        assert_eq!(config.ignore.last().unwrap(), "*.tmp");
        assert_eq!(
            config.ignore.iter().filter(|item| *item == ".git").count(),
            1
        );
        assert_eq!(config.defaults.date, DateSource::Exif);
        assert_eq!(config.defaults.duplicates, DuplicatePolicy::Skip);
        assert!(config.defaults.show_tree);
        assert!(config.defaults.dry_run);
    }

    #[test]
    fn missing_config_uses_defaults() {
        let dir = tempdir().unwrap();
        let config = Config::load_from(&dir.path().join("does-not-exist.toml")).unwrap();
        assert!(config.extensions.is_empty());
        assert_eq!(config.ignore, default_ignore_patterns());
        assert!(config.ignore_defaults);
        assert_eq!(config.defaults.date, DateSource::Modified);
        assert_eq!(config.defaults.duplicates, DuplicatePolicy::Rename);
        assert!(!config.defaults.show_tree);
        assert!(!config.defaults.dry_run);
    }

    #[test]
    fn builtin_ignores_can_be_disabled() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "ignore_defaults = false\nignore = [\"*.tmp\"]\n").unwrap();

        let config = Config::load_from(&path).unwrap();
        assert!(!config.ignore_defaults);
        assert_eq!(config.ignore, vec!["*.tmp"]);
    }

    #[test]
    fn ignore_matching_is_case_insensitive() {
        let patterns = vec!["thumbs.db".to_string(), "*.tmp".to_string()];
        assert!(matches_ignore("Thumbs.DB", &patterns));
        assert!(matches_ignore("FILE.TMP", &patterns));
        assert!(!matches_ignore("notes.txt", &patterns));
    }

    #[test]
    fn invalid_config_values_are_rejected() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "[extensions]\nfoo = \"Nonsense\"\n").unwrap();
        assert!(Config::load_from(&path).is_err());

        fs::write(&path, "[defaults]\ndate = \"nope\"\n").unwrap();
        assert!(Config::load_from(&path).is_err());

        fs::write(&path, "[defaults]\nduplicates = \"explode\"\n").unwrap();
        assert!(Config::load_from(&path).is_err());
    }
}
