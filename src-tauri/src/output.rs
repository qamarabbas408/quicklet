use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use chrono::Local;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use crate::input::{InputFile, InputState, ensure_not_converting};
use crate::{
    compress, image_conversion, image_metadata, naming, note_menu_shown, split_input_path,
};

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConversionFile {
    pub(crate) name: String,
    pub(crate) pages: usize,
    pub(crate) bytes_written: u64,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConversionCompression {
    pub(crate) original_bytes: u64,
    pub(crate) output_bytes: u64,
    pub(crate) saved_bytes: u64,
    pub(crate) reduction_percent: f64,
    pub(crate) preset: String,
    pub(crate) status: String,
    pub(crate) images_recompressed: usize,
    pub(crate) images_skipped: usize,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConversionResult {
    pub(crate) pages: usize,
    pub(crate) bytes_written: u64,
    pub(crate) name: String,
    pub(crate) directory: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) files: Option<Vec<ConversionFile>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) compression: Option<ConversionCompression>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image: Option<ConversionImage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_compression: Option<ImageCompressionReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) image_resize: Option<ImageResizeReport>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) archive: Option<ArchiveReport>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveReport {
    pub(crate) entries: usize,
    pub(crate) skipped: usize,
    pub(crate) input_bytes: u64,
    pub(crate) output_bytes: u64,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageResizeReport {
    pub(crate) format: String,
    pub(crate) format_label: String,
    pub(crate) source_width: u32,
    pub(crate) source_height: u32,
    pub(crate) output_width: u32,
    pub(crate) output_height: u32,
    pub(crate) output_bytes: u64,
    pub(crate) mode: String,
    pub(crate) filter: String,
    pub(crate) orientation_applied: bool,
    pub(crate) no_op: bool,
    pub(crate) metadata: image_metadata::ImageMetadataSummary,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImageCompressionReport {
    pub(crate) format: String,
    pub(crate) format_label: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) original_bytes: u64,
    pub(crate) output_bytes: u64,
    pub(crate) saved_bytes: u64,
    pub(crate) reduction_percent: f64,
    pub(crate) status: String,
    pub(crate) had_alpha: bool,
    pub(crate) jpeg_quality: Option<u8>,
    pub(crate) metadata: image_metadata::ImageMetadataSummary,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ConversionImage {
    pub(crate) format: String,
    pub(crate) format_label: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) had_alpha: bool,
    pub(crate) flattened: bool,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputInfo {
    pub(crate) name: String,
    pub(crate) directory: String,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputDirectoryInfo {
    pub(crate) directory: String,
}

pub(crate) fn file_name_and_directory(path: &Path) -> (String, String) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output.pdf".to_string());
    let directory = path
        .parent()
        .map(|directory| directory.display().to_string())
        .unwrap_or_default();
    (name, directory)
}

pub(crate) fn file_result(output: &Path, pages: usize, bytes_written: u64) -> ConversionResult {
    let (name, directory) = file_name_and_directory(output);
    ConversionResult {
        pages,
        bytes_written,
        name,
        directory,
        files: None,
        compression: None,
        image: None,
        image_compression: None,
        image_resize: None,
        archive: None,
    }
}

/// Forgets the chosen destination and the last result.
pub(crate) fn clear_outputs(state: &InputState) {
    if let Ok(mut output_path) = state.output_path.lock() {
        *output_path = None;
    }
    if let Ok(mut split_output_dir) = state.split_output_dir.lock() {
        *split_output_dir = None;
    }
    if let Ok(mut last_output) = state.last_output.lock() {
        *last_output = None;
    }
    if let Ok(mut last_output_directory) = state.last_output_directory.lock() {
        *last_output_directory = None;
    }
}

struct SaveDialogSpec {
    title: &'static str,
    filter_label: &'static str,
    filter_extensions: Vec<&'static str>,
    extension: String,
    default_name: String,
}

fn save_dialog_spec(
    action_id: &str,
    files: &[InputFile],
    preset: Option<&str>,
    format: Option<&str>,
    now: chrono::DateTime<Local>,
) -> Result<SaveDialogSpec, String> {
    match action_id {
        "images.convert_format" => {
            let format = format
                .and_then(image_conversion::ImageFormat::parse)
                .ok_or_else(|| "Choose an output format first.".to_string())?;
            let extension = format.extension();
            Ok(SaveDialogSpec {
                title: "Save image",
                filter_label: format.label(),
                filter_extensions: vec![extension],
                extension: extension.to_string(),
                default_name: naming::image_output_name(&files[0].path, extension, now),
            })
        }
        "images.compress" => {
            let (label, extensions, extension) =
                compression_output_spec(files[0].extension.as_deref()).ok_or_else(|| {
                    "Compression supports PNG, JPEG, and WebP images only.".to_string()
                })?;
            Ok(SaveDialogSpec {
                title: "Save compressed image",
                filter_label: label,
                filter_extensions: extensions,
                extension: extension.to_string(),
                default_name: naming::image_compression_output_name(&files[0].path, extension, now),
            })
        }
        "images.resize" => {
            let (label, extensions, extension) =
                compression_output_spec(files[0].extension.as_deref()).ok_or_else(|| {
                    "Resizing supports PNG, JPEG, and WebP images only.".to_string()
                })?;
            Ok(SaveDialogSpec {
                title: "Save resized image",
                filter_label: label,
                filter_extensions: extensions,
                extension: extension.to_string(),
                default_name: naming::image_resize_output_name(&files[0].path, extension, now),
            })
        }
        "archive.create_zip" => Ok(SaveDialogSpec {
            title: "Save ZIP archive",
            filter_label: "ZIP archive",
            filter_extensions: vec!["zip"],
            extension: "zip".to_string(),
            default_name: archive_default_name(files, now),
        }),
        _ => {
            let compression_preset = if action_id == "pdf.compress" {
                let preset =
                    preset.ok_or_else(|| "Choose a compression preset first.".to_string())?;
                Some(
                    compress::CompressionPreset::parse(preset)
                        .ok_or_else(|| "Choose a valid compression preset.".to_string())?,
                )
            } else {
                None
            };
            let default_name = naming::default_output_name(action_id, compression_preset, now)
                .ok_or_else(|| "This action does not use a single output file.".to_string())?;
            Ok(SaveDialogSpec {
                title: "Save PDF",
                filter_label: "PDF",
                filter_extensions: vec!["pdf"],
                extension: "pdf".to_string(),
                default_name,
            })
        }
    }
}

#[tauri::command]
pub(crate) async fn choose_output(
    app: AppHandle,
    window: WebviewWindow,
    preset: Option<String>,
    format: Option<String>,
) -> Result<Option<OutputInfo>, String> {
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;
    let action_id = state
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None)
        .ok_or_else(|| "Choose an action first.".to_string())?;
    let files = state
        .files
        .lock()
        .map(|files| files.clone())
        .unwrap_or_default();

    if files.is_empty() {
        return Err("Add files before choosing an output.".to_string());
    }

    let spec = save_dialog_spec(
        &action_id,
        &files,
        preset.as_deref(),
        format.as_deref(),
        Local::now(),
    )?;
    let SaveDialogSpec {
        title,
        filter_label,
        filter_extensions,
        extension,
        default_name,
    } = spec;

    state.dialog_open.store(true, Ordering::SeqCst);

    let dialog = app
        .dialog()
        .file()
        .set_title(title)
        .set_parent(&window)
        .add_filter(filter_label, &filter_extensions)
        .set_file_name(default_name);

    let dialog = if action_id == "archive.create_zip" {
        if let Some(parent) = files.first().and_then(|file| file.path.parent()) {
            dialog.set_directory(parent)
        } else {
            dialog
        }
    } else {
        dialog
    };

    let (sender, receiver) = std::sync::mpsc::channel();
    dialog.save_file(move |path| {
        let _ = sender.send(path);
    });

    let received =
        tauri::async_runtime::spawn_blocking(move || receiver.recv().ok().flatten()).await;

    state.dialog_open.store(false, Ordering::SeqCst);
    note_menu_shown(&app);

    let picked = received.map_err(|error| error.to_string())?;
    let Some(file_path) = picked else {
        return Ok(None);
    };

    let path = ensure_output_path(
        file_path.into_path().map_err(|error| error.to_string())?,
        &extension,
    )?;
    let (name, directory) = file_name_and_directory(&path);

    clear_outputs(&state);
    if let Ok(mut output_path) = state.output_path.lock() {
        *output_path = Some(path);
    }

    Ok(Some(OutputInfo { name, directory }))
}

#[tauri::command]
pub(crate) async fn choose_output_directory(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<OutputDirectoryInfo>, String> {
    split_input_path(&app)?;
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;

    state.dialog_open.store(true, Ordering::SeqCst);

    let dialog = app
        .dialog()
        .file()
        .set_title("Choose output folder")
        .set_parent(&window);

    let (sender, receiver) = std::sync::mpsc::channel();
    dialog.pick_folder(move |path| {
        let _ = sender.send(path);
    });

    let received =
        tauri::async_runtime::spawn_blocking(move || receiver.recv().ok().flatten()).await;

    state.dialog_open.store(false, Ordering::SeqCst);
    note_menu_shown(&app);

    let picked = received.map_err(|error| error.to_string())?;
    let Some(folder) = picked else {
        return Ok(None);
    };

    let path = folder.into_path().map_err(|error| error.to_string())?;
    if !path.is_dir() {
        return Err("Choose an existing folder.".to_string());
    }

    clear_outputs(&state);
    if let Ok(mut split_output_dir) = state.split_output_dir.lock() {
        *split_output_dir = Some(path.clone());
    }

    Ok(Some(OutputDirectoryInfo {
        directory: path.display().to_string(),
    }))
}

#[tauri::command]
pub(crate) fn open_output_directory(app: AppHandle) -> Result<(), String> {
    let state = app.state::<InputState>();
    let directory = state
        .last_output_directory
        .lock()
        .map(|directory| directory.clone())
        .unwrap_or(None)
        .or_else(|| {
            state
                .last_output
                .lock()
                .ok()
                .and_then(|path| path.clone())
                .and_then(|path| path.parent().map(PathBuf::from))
        })
        .ok_or_else(|| "No split output yet.".to_string())?;

    app.opener()
        .open_path(directory.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|error| error.to_string())
}

pub(crate) fn last_output_path(state: &InputState) -> Result<PathBuf, String> {
    state
        .last_output
        .lock()
        .map(|output| output.clone())
        .unwrap_or(None)
        .ok_or_else(|| "No converted PDF yet.".to_string())
}

#[tauri::command]
pub(crate) fn reveal_output(app: AppHandle) -> Result<(), String> {
    let path = last_output_path(&app.state::<InputState>())?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn open_output(app: AppHandle) -> Result<(), String> {
    let path = last_output_path(&app.state::<InputState>())?;
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|error| error.to_string())
}

/// Maps a validated source extension to the compression save-dialog label,
/// filter extensions, and canonical output extension.
pub(crate) fn compression_output_spec(
    source_extension: Option<&str>,
) -> Option<(&'static str, Vec<&'static str>, &'static str)> {
    match source_extension {
        Some("jpg") => Some(("JPEG", vec!["jpg", "jpeg"], "jpg")),
        Some("jpeg") => Some(("JPEG", vec!["jpg", "jpeg"], "jpeg")),
        Some("png") => Some(("PNG", vec!["png"], "png")),
        Some("webp") => Some(("WebP", vec!["webp"], "webp")),
        _ => None,
    }
}

/// Normalises the save-dialog path and prevents a corrected extension from
/// silently overwriting a different existing file that the dialog did not ask
/// about.
pub(crate) fn ensure_output_path(path: PathBuf, extension: &str) -> Result<PathBuf, String> {
    let normalized = ensure_extension(path.clone(), extension);
    if normalized != path && normalized.exists() {
        let name = normalized
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| normalized.display().to_string());
        return Err(format!(
            "A file named \"{name}\" already exists. Choose a different name or folder."
        ));
    }
    Ok(normalized)
}

/// Adds `extension` unless the path already has it (`jpg` also accepts `jpeg`).
pub(crate) fn ensure_extension(path: PathBuf, extension: &str) -> PathBuf {
    let current = path
        .extension()
        .and_then(|current| current.to_str())
        .map(str::to_ascii_lowercase);
    let matches = current
        .as_deref()
        .is_some_and(|current| current == extension || (extension == "jpg" && current == "jpeg"));

    if matches {
        path
    } else {
        path.with_extension(extension)
    }
}

pub(crate) fn archive_default_name(files: &[InputFile], now: chrono::DateTime<Local>) -> String {
    let stem = if files.len() == 1 {
        files[0]
            .path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Archive")
    } else {
        "Archive"
    };
    naming::archive_output_name(stem, now)
}

#[cfg(test)]
mod tests {
    use crate::test_dir;

    #[test]
    fn ensure_extension_adds_only_when_missing() {
        use std::path::PathBuf;

        let fix = |name: &str, extension: &str| {
            super::ensure_extension(PathBuf::from(name), extension)
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(fix("photo", "jpg"), "photo.jpg");
        assert_eq!(fix("photo.JPEG", "jpg"), "photo.JPEG");
        assert_eq!(fix("photo.png", "jpg"), "photo.jpg");
        assert_eq!(fix("scan.PDF", "pdf"), "scan.PDF");
        assert_eq!(fix("scan.txt", "pdf"), "scan.pdf");
    }

    #[test]
    fn compression_output_spec_preserves_format_and_extension() {
        assert_eq!(
            super::compression_output_spec(Some("jpg")),
            Some(("JPEG", vec!["jpg", "jpeg"], "jpg"))
        );
        assert_eq!(
            super::compression_output_spec(Some("jpeg")),
            Some(("JPEG", vec!["jpg", "jpeg"], "jpeg"))
        );
        assert_eq!(
            super::compression_output_spec(Some("png")),
            Some(("PNG", vec!["png"], "png"))
        );
        assert_eq!(
            super::compression_output_spec(Some("webp")),
            Some(("WebP", vec!["webp"], "webp"))
        );
        assert_eq!(super::compression_output_spec(Some("gif")), None);
        assert_eq!(super::compression_output_spec(None), None);
    }

    #[test]
    fn corrected_output_extension_does_not_overwrite_an_unconfirmed_file() {
        let dir = test_dir("output-extension-collision");
        let picked = dir.join("photo.png");
        let normalized_existing = dir.join("photo.jpg");
        std::fs::write(&normalized_existing, b"existing").expect("existing output");

        assert!(super::ensure_output_path(picked, "jpg").is_err());

        let fresh = super::ensure_output_path(dir.join("fresh.png"), "jpg")
            .expect("fresh output should be accepted");
        assert_eq!(fresh, dir.join("fresh.jpg"));

        std::fs::remove_dir_all(dir).expect("test directory should be removed");
    }

    #[test]
    fn normalizes_pdf_output_paths() {
        assert_eq!(
            super::ensure_extension(std::path::PathBuf::from("out"), "pdf"),
            std::path::PathBuf::from("out.pdf")
        );
        assert_eq!(
            super::ensure_extension(std::path::PathBuf::from("out.PDF"), "pdf"),
            std::path::PathBuf::from("out.PDF")
        );
    }
}
