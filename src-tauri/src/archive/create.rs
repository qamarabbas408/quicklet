//! Create a ZIP archive from a list of files and folders.
//!
//! The scan happens before any output is created. Files are streamed into a
//! temporary ZIP, then the archive is atomically persisted after a successful
//! finish.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Datelike, Local, Timelike};
use tempfile::NamedTempFile;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::progress::{self, Progress};

pub const MAX_ENTRIES: usize = 100_000;
pub const MAX_TOTAL_INPUT_BYTES: u64 = 16 * 1024 * 1024 * 1024;
pub const MAX_PATH_DEPTH: usize = 64;
pub const MAX_ARCHIVE_PATH_BYTES: usize = 1_024;

const SCAN_PROGRESS_INTERVAL: usize = 256;
const ZIP64_FILE_THRESHOLD: u64 = u32::MAX as u64;
const BUFFER_BYTES: usize = 1024 * 1024;

const STORED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "webp", "heic", "avif", "mp3", "m4a", "aac", "mp4", "mov", "mkv",
    "webm", "zip", "gz", "7z", "rar", "docx", "xlsx", "pptx", "pdf",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateZipLimits {
    pub max_entries: usize,
    pub max_total_bytes: u64,
}

impl Default for CreateZipLimits {
    fn default() -> Self {
        Self {
            max_entries: MAX_ENTRIES,
            max_total_bytes: MAX_TOTAL_INPUT_BYTES,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreateZipSummary {
    pub entries: usize,
    pub skipped: usize,
    pub input_bytes: u64,
    pub output_bytes: u64,
}

#[derive(Debug)]
pub enum CreateZipError {
    NoEntries,
    InputNotFound {
        path: PathBuf,
    },
    InputRead {
        path: PathBuf,
        source: io::Error,
    },
    FileChanged {
        path: PathBuf,
    },
    Scan {
        path: PathBuf,
        reason: String,
    },
    InvalidName {
        path: PathBuf,
    },
    TooManyEntries {
        max: usize,
    },
    TotalTooLarge {
        bytes: u64,
        max: u64,
    },
    PathTooDeep {
        path: PathBuf,
        max: usize,
    },
    ArchivePathTooLong {
        path: PathBuf,
        bytes: usize,
        max: usize,
    },
    OutputInsideInput {
        output: PathBuf,
        input: PathBuf,
    },
    OutputDirectoryInvalid {
        path: PathBuf,
    },
    OutputWrite {
        path: PathBuf,
        source: io::Error,
    },
    Zip {
        path: PathBuf,
        reason: String,
    },
    Cancelled,
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

impl fmt::Display for CreateZipError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoEntries => write!(formatter, "No files or folders were selected."),
            Self::InputNotFound { path } => {
                write!(formatter, "Input not found: {}", file_name(path))
            }
            Self::InputRead { path, .. } => {
                write!(formatter, "Could not read {}.", file_name(path))
            }
            Self::FileChanged { path } => write!(
                formatter,
                "{} changed while the archive was being created.",
                file_name(path)
            ),
            Self::Scan { path, reason } => {
                write!(formatter, "Could not scan {}: {reason}", file_name(path))
            }
            Self::InvalidName { path } => write!(
                formatter,
                "A file name could not be represented in UTF-8: {}",
                path.display()
            ),
            Self::TooManyEntries { max } => {
                write!(
                    formatter,
                    "The selection has more than {max} archive entries."
                )
            }
            Self::TotalTooLarge { bytes, max } => write!(
                formatter,
                "The selection is too large ({:.1} GiB). The limit is {:.1} GiB.",
                *bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                *max as f64 / (1024.0 * 1024.0 * 1024.0)
            ),
            Self::PathTooDeep { path, max } => write!(
                formatter,
                "{} is nested more than {max} folders deep.",
                file_name(path)
            ),
            Self::ArchivePathTooLong { path, bytes, max } => write!(
                formatter,
                "The archive path for {} is {bytes} bytes; the limit is {max} bytes.",
                file_name(path)
            ),
            Self::OutputInsideInput { output, input } => write!(
                formatter,
                "The output {} cannot be inside the input folder {}.",
                output.display(),
                input.display()
            ),
            Self::OutputDirectoryInvalid { path } => {
                write!(
                    formatter,
                    "Output folder does not exist: {}",
                    path.display()
                )
            }
            Self::OutputWrite { path, .. } => {
                write!(formatter, "Could not write {}.", file_name(path))
            }
            Self::Zip { path, reason } => {
                write!(formatter, "Could not create {}: {reason}", file_name(path))
            }
            Self::Cancelled => write!(formatter, "Archive creation cancelled."),
        }
    }
}

impl std::error::Error for CreateZipError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InputRead { source, .. } | Self::OutputWrite { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<progress::Cancelled> for CreateZipError {
    fn from(_: progress::Cancelled) -> Self {
        Self::Cancelled
    }
}

impl progress::OperationError for CreateZipError {
    fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }
}

/// Creates a ZIP archive. Existing output is replaced only after the native
/// save dialog has confirmed the overwrite.
pub fn create_zip_with_progress(
    inputs: &[PathBuf],
    output: &Path,
    progress: &mut impl Progress,
) -> Result<CreateZipSummary, CreateZipError> {
    create_zip_with_limits(inputs, output, progress, CreateZipLimits::default())
}

fn create_zip_with_limits(
    inputs: &[PathBuf],
    output: &Path,
    progress: &mut impl Progress,
    limits: CreateZipLimits,
) -> Result<CreateZipSummary, CreateZipError> {
    if inputs.is_empty() {
        return Err(CreateZipError::NoEntries);
    }
    ensure_output_not_inside_inputs(inputs, output)?;

    progress.step("scanning", 0, 0)?;
    let scan = scan_inputs(inputs, limits, progress)?;
    if scan.entries.is_empty() {
        return Err(CreateZipError::NoEntries);
    }

    let output_parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !output_parent.is_dir() {
        return Err(CreateZipError::OutputDirectoryInvalid {
            path: output_parent.to_path_buf(),
        });
    }

    let mut temp =
        NamedTempFile::new_in(output_parent).map_err(|source| CreateZipError::OutputWrite {
            path: output.to_path_buf(),
            source,
        })?;
    let total_input_bytes = scan.total_bytes;
    let total_progress = usize::try_from(total_input_bytes).unwrap_or(usize::MAX);
    let mut processed: u64 = 0;
    let mut buffer = vec![0u8; BUFFER_BYTES];

    {
        let mut writer = ZipWriter::new(temp.as_file_mut());
        for entry in &scan.entries {
            progress.step(
                "archiving",
                usize::try_from(processed).unwrap_or(usize::MAX),
                total_progress,
            )?;
            let modified = zip_datetime(entry.modified);
            if entry.is_dir {
                let options = SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Stored)
                    .last_modified_time(modified);
                writer
                    .add_directory(entry.name.clone(), options)
                    .map_err(|error| CreateZipError::Zip {
                        path: output.to_path_buf(),
                        reason: error.to_string(),
                    })?;
                continue;
            }

            let options = SimpleFileOptions::default()
                .compression_method(compression_for(&entry.name))
                .last_modified_time(modified)
                .large_file(entry.size > ZIP64_FILE_THRESHOLD);
            writer
                .start_file(entry.name.clone(), options)
                .map_err(|error| CreateZipError::Zip {
                    path: output.to_path_buf(),
                    reason: error.to_string(),
                })?;

            let mut source =
                fs::File::open(&entry.path).map_err(|source| CreateZipError::InputRead {
                    path: entry.path.clone(),
                    source,
                })?;
            let mut remaining = entry.size;
            while remaining > 0 {
                let chunk = remaining.min(buffer.len() as u64) as usize;
                let read = source.read(&mut buffer[..chunk]).map_err(|source| {
                    CreateZipError::InputRead {
                        path: entry.path.clone(),
                        source,
                    }
                })?;
                if read == 0 {
                    return Err(CreateZipError::FileChanged {
                        path: entry.path.clone(),
                    });
                }
                writer
                    .write_all(&buffer[..read])
                    .map_err(|error| CreateZipError::OutputWrite {
                        path: output.to_path_buf(),
                        source: io::Error::other(error.to_string()),
                    })?;
                remaining -= read as u64;
                processed += read as u64;
                progress.step(
                    "archiving",
                    usize::try_from(processed).unwrap_or(usize::MAX),
                    total_progress,
                )?;
            }
            let mut extra = [0u8; 1];
            if source
                .read(&mut extra)
                .map_err(|source| CreateZipError::InputRead {
                    path: entry.path.clone(),
                    source,
                })?
                > 0
            {
                return Err(CreateZipError::FileChanged {
                    path: entry.path.clone(),
                });
            }
        }

        progress.step("finalizing", 0, 0)?;
        let file = writer.finish().map_err(|error| CreateZipError::Zip {
            path: output.to_path_buf(),
            reason: error.to_string(),
        })?;
        file.sync_all()
            .map_err(|source| CreateZipError::OutputWrite {
                path: output.to_path_buf(),
                source,
            })?;
    }

    let output_bytes = temp
        .as_file()
        .metadata()
        .map_err(|source| CreateZipError::OutputWrite {
            path: output.to_path_buf(),
            source,
        })?
        .len();

    temp.persist(output)
        .map_err(|error| CreateZipError::OutputWrite {
            path: output.to_path_buf(),
            source: error.error,
        })?;
    if let Ok(directory) = fs::File::open(output_parent) {
        let _ = directory.sync_all();
    }

    Ok(CreateZipSummary {
        entries: scan.entries.len(),
        skipped: scan.skipped,
        input_bytes: scan.total_bytes,
        output_bytes,
    })
}

struct ScannedEntry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
    modified: Option<SystemTime>,
}

struct ScanResult {
    entries: Vec<ScannedEntry>,
    skipped: usize,
    total_bytes: u64,
}

fn scan_inputs(
    inputs: &[PathBuf],
    limits: CreateZipLimits,
    progress: &mut impl Progress,
) -> Result<ScanResult, CreateZipError> {
    let mut entries = Vec::new();
    let mut skipped = 0usize;
    let mut total_bytes = 0u64;
    let mut used_roots = HashSet::new();
    let mut scanned = 0usize;

    for input in inputs {
        let metadata = fs::symlink_metadata(input).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CreateZipError::InputNotFound {
                    path: input.clone(),
                }
            } else {
                CreateZipError::InputRead {
                    path: input.clone(),
                    source: error,
                }
            }
        })?;

        if metadata.file_type().is_symlink() {
            skipped += 1;
            continue;
        }

        let file_type = metadata.file_type();
        let name = input
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| CreateZipError::InvalidName {
                path: input.clone(),
            })?;
        if is_junk(name, file_type.is_dir()) {
            skipped += 1;
            continue;
        }

        let root_name = unique_root_name(name, file_type.is_file(), &mut used_roots);
        if file_type.is_dir() {
            push_entry(
                &mut entries,
                &mut total_bytes,
                &mut scanned,
                limits,
                progress,
                ScannedEntry {
                    path: input.clone(),
                    name: root_name.clone(),
                    is_dir: true,
                    size: 0,
                    modified: metadata.modified().ok(),
                },
            )?;

            let mut skipped_roots = Vec::new();
            for entry in WalkDir::new(input).follow_links(false).sort_by_file_name() {
                let entry = entry.map_err(|error| CreateZipError::Scan {
                    path: error
                        .path()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| input.clone()),
                    reason: error.to_string(),
                })?;
                let path = entry.path();
                if path == input {
                    continue;
                }
                if skipped_roots
                    .iter()
                    .any(|root: &PathBuf| path.starts_with(root))
                {
                    skipped += 1;
                    continue;
                }

                let file_type = entry.file_type();
                let name =
                    entry
                        .file_name()
                        .to_str()
                        .ok_or_else(|| CreateZipError::InvalidName {
                            path: path.to_path_buf(),
                        })?;
                if is_junk(name, file_type.is_dir()) {
                    skipped += 1;
                    if file_type.is_dir() {
                        skipped_roots.push(path.to_path_buf());
                    }
                    continue;
                }
                if file_type.is_symlink() {
                    skipped += 1;
                    continue;
                }

                let relative = path.strip_prefix(input).map_err(|_| CreateZipError::Scan {
                    path: path.to_path_buf(),
                    reason: "path escaped its input root".to_string(),
                })?;
                let relative = relative
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                let archive_name = format!("{root_name}/{relative}");
                let size = if file_type.is_file() {
                    entry
                        .metadata()
                        .map_err(|error| CreateZipError::Scan {
                            path: path.to_path_buf(),
                            reason: error.to_string(),
                        })?
                        .len()
                } else {
                    0
                };
                push_entry(
                    &mut entries,
                    &mut total_bytes,
                    &mut scanned,
                    limits,
                    progress,
                    ScannedEntry {
                        path: path.to_path_buf(),
                        name: archive_name,
                        is_dir: file_type.is_dir(),
                        size,
                        modified: entry
                            .metadata()
                            .ok()
                            .and_then(|metadata| metadata.modified().ok()),
                    },
                )?;
            }
        } else {
            push_entry(
                &mut entries,
                &mut total_bytes,
                &mut scanned,
                limits,
                progress,
                ScannedEntry {
                    path: input.clone(),
                    name: root_name,
                    is_dir: false,
                    size: metadata.len(),
                    modified: metadata.modified().ok(),
                },
            )?;
        }
    }

    Ok(ScanResult {
        entries,
        skipped,
        total_bytes,
    })
}

#[allow(clippy::too_many_arguments)]
fn push_entry(
    entries: &mut Vec<ScannedEntry>,
    total_bytes: &mut u64,
    scanned: &mut usize,
    limits: CreateZipLimits,
    progress: &mut impl Progress,
    entry: ScannedEntry,
) -> Result<(), CreateZipError> {
    validate_archive_name(&entry.path, &entry.name)?;
    if !entry.is_dir {
        *total_bytes =
            total_bytes
                .checked_add(entry.size)
                .ok_or(CreateZipError::TotalTooLarge {
                    bytes: u64::MAX,
                    max: limits.max_total_bytes,
                })?;
        if *total_bytes > limits.max_total_bytes {
            return Err(CreateZipError::TotalTooLarge {
                bytes: *total_bytes,
                max: limits.max_total_bytes,
            });
        }
    }
    entries.push(entry);
    *scanned += 1;
    if entries.len() > limits.max_entries {
        return Err(CreateZipError::TooManyEntries {
            max: limits.max_entries,
        });
    }
    if (*scanned).is_multiple_of(SCAN_PROGRESS_INTERVAL) {
        progress.step("scanning", *scanned, 0)?;
    }
    Ok(())
}

fn validate_archive_name(source: &Path, name: &str) -> Result<(), CreateZipError> {
    let depth = name.split('/').count();
    if depth > MAX_PATH_DEPTH {
        return Err(CreateZipError::PathTooDeep {
            path: source.to_path_buf(),
            max: MAX_PATH_DEPTH,
        });
    }
    let bytes = name.len();
    if bytes > MAX_ARCHIVE_PATH_BYTES {
        return Err(CreateZipError::ArchivePathTooLong {
            path: source.to_path_buf(),
            bytes,
            max: MAX_ARCHIVE_PATH_BYTES,
        });
    }
    Ok(())
}

fn unique_root_name(name: &str, is_file: bool, used: &mut HashSet<String>) -> String {
    if used.insert(name.to_string()) {
        return name.to_string();
    }
    let (stem, extension) = if is_file {
        match name.rfind('.') {
            Some(index) if index > 0 => (&name[..index], &name[index..]),
            _ => (name, ""),
        }
    } else {
        (name, "")
    };
    for suffix in 2u32.. {
        let candidate = format!("{stem} ({suffix}){extension}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    unreachable!("u32 suffix space exhausted")
}

fn is_junk(name: &str, is_dir: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    name == ".DS_Store"
        || name.starts_with("._")
        || lower == "thumbs.db"
        || lower == "desktop.ini"
        || (is_dir && matches!(name, ".Spotlight-V100" | ".Trashes" | "__MACOSX"))
}

fn compression_for(name: &str) -> CompressionMethod {
    let extension = Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if extension
        .as_deref()
        .is_some_and(|extension| STORED_EXTENSIONS.contains(&extension))
    {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    }
}

fn zip_datetime(modified: Option<SystemTime>) -> zip::DateTime {
    let Some(modified) = modified else {
        return default_zip_datetime();
    };
    let datetime: DateTime<Local> = modified.into();
    let year = datetime.year().clamp(1980, 2107) as u16;
    zip::DateTime::from_date_and_time(
        year,
        datetime.month() as u8,
        datetime.day() as u8,
        datetime.hour() as u8,
        datetime.minute() as u8,
        datetime.second().min(58) as u8,
    )
    .unwrap_or_else(|_| default_zip_datetime())
}

fn default_zip_datetime() -> zip::DateTime {
    zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0)
        .expect("1980-01-01 is a valid DOS timestamp")
}

fn ensure_output_not_inside_inputs(
    inputs: &[PathBuf],
    output: &Path,
) -> Result<(), CreateZipError> {
    let output_parent = output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_output_parent =
        fs::canonicalize(output_parent).map_err(|_| CreateZipError::OutputDirectoryInvalid {
            path: output_parent.to_path_buf(),
        })?;
    let canonical_output = fs::canonicalize(output).ok();

    for input in inputs {
        let Ok(metadata) = fs::symlink_metadata(input) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let canonical_input =
            fs::canonicalize(input).map_err(|_| CreateZipError::InputNotFound {
                path: input.clone(),
            })?;
        let inside = canonical_output_parent == canonical_input
            || canonical_output_parent.starts_with(&canonical_input)
            || canonical_output.as_ref().is_some_and(|output| {
                output == &canonical_input || output.starts_with(&canonical_input)
            });
        if inside {
            return Err(CreateZipError::OutputInsideInput {
                output: output.to_path_buf(),
                input: input.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::testing::Recorder;
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};
    use tempfile::tempdir;
    use zip::ZipArchive;

    fn write(path: &Path, contents: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn zip_names(path: &Path) -> Vec<String> {
        let file = fs::File::open(path).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().to_string())
            .collect()
    }

    fn zip_contents(path: &Path, name: &str) -> Vec<u8> {
        let file = fs::File::open(path).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        let mut entry = archive.by_name(name).unwrap();
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).unwrap();
        contents
    }

    #[test]
    fn creates_a_folder_tree_and_preserves_empty_directories() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join("nested/hello.txt"), b"hello");
        fs::create_dir_all(input.join("empty")).unwrap();
        let output = dir.path().join("out.zip");

        let summary =
            create_zip_with_progress(std::slice::from_ref(&input), &output, &mut ()).unwrap();

        assert_eq!(summary.entries, 4);
        let names = zip_names(&output);
        assert!(names.contains(&"folder/nested/hello.txt".to_string()));
        assert!(names.contains(&"folder/empty/".to_string()));
        assert_eq!(zip_contents(&output, "folder/nested/hello.txt"), b"hello");
    }

    #[test]
    fn archives_a_single_file_round_trip() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("hello.txt");
        write(&input, b"hello");
        let output = dir.path().join("out.zip");

        let summary = create_zip_with_progress(&[input], &output, &mut ()).unwrap();

        assert_eq!(summary.entries, 1);
        assert_eq!(zip_names(&output), vec!["hello.txt"]);
        assert_eq!(zip_contents(&output, "hello.txt"), b"hello");
    }

    #[test]
    fn replaces_an_existing_destination_after_finishing() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("hello.txt");
        write(&input, b"hello");
        let output = dir.path().join("out.zip");
        write(&output, b"old");

        create_zip_with_progress(&[input], &output, &mut ()).unwrap();

        assert_eq!(zip_contents(&output, "hello.txt"), b"hello");
    }

    #[test]
    fn rejects_paths_deeper_than_the_limit() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        let mut nested = root.clone();
        for index in 0..65 {
            nested = nested.join(format!("d{index}"));
        }
        write(&nested.join("deep.txt"), b"deep");
        let output = dir.path().join("out.zip");

        let result = create_zip_with_progress(&[root], &output, &mut ());
        assert!(matches!(result, Err(CreateZipError::PathTooDeep { .. })));
        assert!(!output.exists());
    }

    #[test]
    fn handles_mixed_inputs_and_duplicate_root_names() {
        let dir = tempdir().unwrap();
        let first = dir.path().join("a");
        let second = dir.path().join("b");
        write(&first.join("movie.txt"), b"first");
        write(&second.join("movie.txt"), b"second");
        let output = dir.path().join("out.zip");

        let summary = create_zip_with_progress(
            &[first.join("movie.txt"), second.join("movie.txt")],
            &output,
            &mut (),
        )
        .unwrap();

        assert_eq!(summary.entries, 2);
        let names = zip_names(&output);
        assert!(names.contains(&"movie.txt".to_string()));
        assert!(names.contains(&"movie (2).txt".to_string()));
    }

    #[test]
    fn excludes_junk_and_counts_it_but_keeps_hidden_files() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join(".DS_Store"), b"junk");
        write(&input.join("._resource"), b"junk");
        write(&input.join("Thumbs.db"), b"junk");
        write(&input.join("desktop.ini"), b"junk");
        write(&input.join(".env"), b"keep");
        fs::create_dir_all(input.join("__MACOSX")).unwrap();
        let output = dir.path().join("out.zip");

        let summary =
            create_zip_with_progress(std::slice::from_ref(&input), &output, &mut ()).unwrap();

        assert!(summary.skipped >= 5);
        let names = zip_names(&output);
        assert!(names.contains(&"folder/.env".to_string()));
        assert!(!names.iter().any(|name| name.ends_with(".DS_Store")));
        assert!(!names.iter().any(|name| name.contains("__MACOSX")));
    }

    #[test]
    fn writes_non_ascii_names_with_the_utf8_flag_and_uses_stored_for_compressed_formats() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("résumé.txt");
        write(&input, b"unicode");
        let pdf = dir.path().join("document.pdf");
        write(&pdf, b"pdf");
        let output = dir.path().join("out.zip");

        create_zip_with_progress(&[input, pdf], &output, &mut ()).unwrap();

        let bytes = fs::read(&output).unwrap();
        let name = "résumé.txt".as_bytes();
        assert!(bytes.windows(name.len()).any(|window| window == name));
        // Central directory flags are at offset 8 from the PK\x01\x02 signature.
        let mut found_utf8 = false;
        let mut found_stored = false;
        let mut index = 0;
        while let Some(offset) = bytes[index..]
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
        {
            let start = index + offset;
            let flags = u16::from_le_bytes([bytes[start + 8], bytes[start + 9]]);
            let method = u16::from_le_bytes([bytes[start + 10], bytes[start + 11]]);
            let name_len = u16::from_le_bytes([bytes[start + 28], bytes[start + 29]]) as usize;
            let extra_len = u16::from_le_bytes([bytes[start + 30], bytes[start + 31]]) as usize;
            let comment_len = u16::from_le_bytes([bytes[start + 32], bytes[start + 33]]) as usize;
            let name_start = start + 46;
            let entry_name = &bytes[name_start..name_start + name_len];
            if entry_name == name {
                found_utf8 = flags & (1 << 11) != 0;
            }
            if entry_name == b"document.pdf" {
                found_stored = method == 0;
            }
            index = name_start + name_len + extra_len + comment_len;
        }
        assert!(found_utf8);
        assert!(found_stored);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn skips_symlinks_without_following_them() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join("real.txt"), b"real");

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            symlink(input.join("real.txt"), input.join("link.txt")).unwrap();
            symlink(dir.path().join("missing"), input.join("link-dir")).unwrap();
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::symlink_file;

            if let Err(error) = symlink_file(input.join("real.txt"), input.join("link.txt")) {
                println!("skipping symlink test: Windows refused to create a symlink: {error}");
                return;
            }
            if let Err(error) = symlink_file(dir.path().join("missing"), input.join("link-dir")) {
                println!(
                    "skipping symlink test: Windows refused to create a dangling symlink: {error}"
                );
                return;
            }
        }

        let output = dir.path().join("out.zip");
        let summary =
            create_zip_with_progress(std::slice::from_ref(&input), &output, &mut ()).unwrap();

        assert!(summary.skipped >= 2);
        let names = zip_names(&output);
        assert!(names.contains(&"folder/real.txt".to_string()));
        assert!(!names.iter().any(|name| name.contains("link")));
    }

    #[test]
    fn rejects_output_inside_an_input_folder() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join("file.txt"), b"x");
        let output = input.join("self.zip");

        let result = create_zip_with_progress(std::slice::from_ref(&input), &output, &mut ());
        assert!(matches!(
            result,
            Err(CreateZipError::OutputInsideInput { .. })
        ));
    }

    #[test]
    fn enforces_injected_entry_and_size_limits() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join("one.txt"), b"1");
        write(&input.join("two.txt"), b"2");
        let output = dir.path().join("out.zip");
        let limits = CreateZipLimits {
            max_entries: 2,
            max_total_bytes: 100,
        };
        assert!(matches!(
            create_zip_with_limits(std::slice::from_ref(&input), &output, &mut (), limits),
            Err(CreateZipError::TooManyEntries { .. })
        ));

        let limits = CreateZipLimits {
            max_entries: 100,
            max_total_bytes: 1,
        };
        assert!(matches!(
            create_zip_with_limits(std::slice::from_ref(&input), &output, &mut (), limits),
            Err(CreateZipError::TotalTooLarge { .. })
        ));
    }

    #[test]
    fn cancellation_removes_temp_and_preserves_existing_destination() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("folder");
        write(&input.join("file.txt"), &vec![b'x'; 2 * 1024 * 1024]);
        let output = dir.path().join("out.zip");
        write(&output, b"existing");

        for cancel_at in 0..5 {
            let result = create_zip_with_progress(
                std::slice::from_ref(&input),
                &output,
                &mut Recorder::cancelling_at(cancel_at),
            );
            assert!(matches!(result, Err(CreateZipError::Cancelled)));
            assert_eq!(fs::read(&output).unwrap(), b"existing");
            assert_eq!(
                fs::read_dir(dir.path()).unwrap().count(),
                2,
                "step {cancel_at}"
            );
        }
    }

    #[test]
    #[ignore]
    fn probe_large_folder_peak_memory() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("payload");
        fs::create_dir(&input).unwrap();
        let file = fs::File::create(input.join("large.bin")).unwrap();
        file.set_len(2 * 1024 * 1024 * 1024).unwrap();
        drop(file);
        let output = dir.path().join("large.zip");
        let started = Instant::now();

        let summary = create_zip_with_progress(&[input], &output, &mut ()).unwrap();

        println!(
            "large-folder entries={} input={} output={} duration={:.3}s",
            summary.entries,
            summary.input_bytes,
            summary.output_bytes,
            started.elapsed().as_secs_f64()
        );
    }

    #[test]
    #[ignore]
    fn probe_large_file_cancel_latency() {
        struct CancelAfter {
            start: Instant,
            delay: Duration,
            cancelled_at: Option<Instant>,
        }
        impl Progress for CancelAfter {
            fn step(
                &mut self,
                _: &'static str,
                _: usize,
                _: usize,
            ) -> Result<(), progress::Cancelled> {
                if self.start.elapsed() >= self.delay {
                    self.cancelled_at.get_or_insert_with(Instant::now);
                    return Err(progress::Cancelled);
                }
                Ok(())
            }
        }

        let dir = tempdir().unwrap();
        let input = dir.path().join("payload");
        fs::create_dir(&input).unwrap();
        let file = fs::File::create(input.join("large.bin")).unwrap();
        file.set_len(2 * 1024 * 1024 * 1024).unwrap();
        drop(file);
        let output = dir.path().join("large.zip");
        let start = Instant::now();
        let mut progress = CancelAfter {
            start,
            delay: Duration::from_millis(200),
            cancelled_at: None,
        };

        let result = create_zip_with_progress(&[input], &output, &mut progress);

        assert!(matches!(result, Err(CreateZipError::Cancelled)));
        assert!(!output.exists());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        if let Some(cancelled_at) = progress.cancelled_at {
            println!(
                "cancel-latency {:.3}s",
                cancelled_at
                    .duration_since(progress.start + progress.delay)
                    .as_secs_f64()
            );
        } else {
            panic!("the test did not reach a cancellation checkpoint");
        }
    }

    struct MutateOnArchive {
        path: PathBuf,
        truncate: bool,
        done: bool,
    }

    impl Progress for MutateOnArchive {
        fn step(
            &mut self,
            stage: &'static str,
            _: usize,
            _: usize,
        ) -> Result<(), progress::Cancelled> {
            if stage == "archiving" && !self.done {
                self.done = true;
                if self.truncate {
                    fs::OpenOptions::new()
                        .write(true)
                        .open(&self.path)
                        .unwrap()
                        .set_len(3)
                        .unwrap();
                } else {
                    fs::OpenOptions::new()
                        .append(true)
                        .open(&self.path)
                        .unwrap()
                        .write_all(b"grown")
                        .unwrap();
                }
            }
            Ok(())
        }
    }

    #[test]
    fn fails_when_a_file_changes_after_scanning() {
        let dir = tempdir().unwrap();
        let input = dir.path().join("file.txt");
        write(&input, b"original contents");
        let output = dir.path().join("out.zip");

        for truncate in [true, false] {
            let result = create_zip_with_progress(
                std::slice::from_ref(&input),
                &output,
                &mut MutateOnArchive {
                    path: input.clone(),
                    truncate,
                    done: false,
                },
            );
            assert!(matches!(result, Err(CreateZipError::FileChanged { .. })));
            assert!(!output.exists());
        }
    }

    #[test]
    fn missing_input_fails_without_output() {
        let dir = tempdir().unwrap();
        let output = dir.path().join("out.zip");
        let result = create_zip_with_progress(&[dir.path().join("missing")], &output, &mut ());
        assert!(matches!(result, Err(CreateZipError::InputNotFound { .. })));
        assert!(!output.exists());
    }
}
