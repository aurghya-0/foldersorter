use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use clap::ValueEnum;
use exif::{In, Reader, Tag, Value};
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum DateSource {
    #[default]
    Modified,
    Created,
    Exif,
}

impl DateSource {
    pub fn from_config(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "modified" | "modify" | "mtime" => Some(DateSource::Modified),
            "created" | "create" | "birth" | "ctime" => Some(DateSource::Created),
            "exif" | "capture" | "taken" => Some(DateSource::Exif),
            _ => None,
        }
    }
}

pub fn file_date(path: &Path, metadata: Option<&fs::Metadata>, source: DateSource) -> SystemTime {
    let modified = metadata.and_then(|meta| meta.modified().ok());
    let created = metadata.and_then(|meta| meta.created().ok());
    let value = match source {
        DateSource::Modified => modified,
        DateSource::Created => created.or(modified),
        DateSource::Exif => exif_date(path).or(modified),
    };
    value.unwrap_or_else(SystemTime::now)
}

pub fn folder_latest_date(path: &Path, source: DateSource) -> SystemTime {
    let mut latest: Option<SystemTime> = None;
    let mut stack: Vec<PathBuf> = vec![path.to_path_buf()];

    while let Some(dir) = stack.pop() {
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
            if file_type.is_dir() {
                stack.push(entry.path());
            } else if file_type.is_file() {
                let metadata = entry.metadata().ok();
                let stamp = file_date(&entry.path(), metadata.as_ref(), source);
                latest = Some(match latest {
                    Some(current) => current.max(stamp),
                    None => stamp,
                });
            }
        }
    }

    latest
        .or_else(|| {
            let metadata = fs::metadata(path).ok()?;
            match source {
                DateSource::Created => metadata.created().ok().or_else(|| metadata.modified().ok()),
                _ => metadata.modified().ok(),
            }
        })
        .unwrap_or_else(SystemTime::now)
}

pub fn folder_latest_modified(path: &Path) -> SystemTime {
    folder_latest_date(path, DateSource::Modified)
}

fn exif_eligible(path: &Path) -> bool {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_lowercase())
        .unwrap_or_default();
    matches!(
        extension.as_str(),
        "jpg" | "jpeg" | "tif" | "tiff" | "heic" | "heif" | "webp"
    )
}

pub fn exif_date(path: &Path) -> Option<SystemTime> {
    if !exif_eligible(path) {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let exif = Reader::new().read_from_container(&mut reader).ok()?;

    for tag in [Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime] {
        let field = exif
            .get_field(tag, In::PRIMARY)
            .or_else(|| exif.fields().find(|field| field.tag == tag));
        let Some(field) = field else {
            continue;
        };
        let Value::Ascii(values) = &field.value else {
            continue;
        };
        let Some(raw) = values.first() else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(raw) else {
            continue;
        };
        let text = text.trim_end_matches('\0').trim();
        let Ok(naive) = NaiveDateTime::parse_from_str(text, "%Y:%m:%d %H:%M:%S") else {
            continue;
        };
        if let Some(local) = Local
            .from_local_datetime(&naive)
            .single()
            .or_else(|| Local.from_local_datetime(&naive).earliest())
        {
            return Some(local_to_system_time(local));
        }
    }
    None
}

fn local_to_system_time(datetime: DateTime<Local>) -> SystemTime {
    let seconds = datetime.timestamp();
    let nanos = datetime.timestamp_subsec_nanos() as u64;
    if seconds >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds as u64) + Duration::from_nanos(nanos)
    } else {
        SystemTime::UNIX_EPOCH - Duration::from_secs(seconds.unsigned_abs())
            + Duration::from_nanos(nanos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_jpeg_with_exif(path: &Path, timestamp: &str) {
        let text = format!("{timestamp}\0");
        assert_eq!(text.len(), 20);

        let mut tiff = Vec::new();
        tiff.extend_from_slice(b"MM\x00\x2a\x00\x00\x00\x08");
        // IFD0: one entry pointing to the Exif sub-IFD at offset 26.
        tiff.extend_from_slice(&[0x00, 0x01]);
        tiff.extend_from_slice(&[0x87, 0x69, 0x00, 0x04, 0x00, 0x00, 0x00, 0x01]);
        tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x1a]);
        tiff.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        // Exif sub-IFD at offset 26: DateTimeOriginal pointing to offset 44.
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
        file.extend_from_slice(&[0xFF, 0xD8]);
        file.extend_from_slice(&[0xFF, 0xE1]);
        file.extend_from_slice(&length.to_be_bytes());
        file.extend_from_slice(&payload);
        file.extend_from_slice(&[0xFF, 0xD9]);

        fs::write(path, file).unwrap();
    }

    #[test]
    fn reads_exif_capture_date() {
        let dir = tempdir().unwrap();
        let photo = dir.path().join("photo.jpg");
        write_jpeg_with_exif(&photo, "2023:07:15 10:30:00");

        let stamp = exif_date(&photo).expect("exif date");
        assert_eq!(
            DateTime::<Local>::from(stamp).format("%Y-%m").to_string(),
            "2023-07"
        );
    }

    #[test]
    fn exif_falls_back_to_modified_for_non_images() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("notes.txt");
        fs::write(&file, b"x").unwrap();
        let metadata = fs::metadata(&file).unwrap();
        let date = file_date(&file, Some(&metadata), DateSource::Exif);
        assert_eq!(date, metadata.modified().unwrap());
    }
}
