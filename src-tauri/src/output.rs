use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use chrono::Local;
use tauri::{AppHandle, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tempfile::NamedTempFile;

use crate::input::{InputFile, InputState, ensure_not_converting};
use crate::settings::model::{OutputSettings, SaveLocation};
use crate::settings::store::SettingsState;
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fallback_reason: Option<String>,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OutputDirectoryInfo {
    pub(crate) directory: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fallback_reason: Option<String>,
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

#[derive(Debug, PartialEq, Eq)]
enum OutputResolution {
    Dialog { fallback_reason: Option<String> },
    Resolved(PathBuf),
}

fn folder_problem(folder: &Path, writable: &dyn Fn(&Path) -> bool) -> Option<String> {
    if !folder.exists() {
        Some("The output folder does not exist.".to_string())
    } else if !folder.is_dir() {
        Some("The output folder is not a directory.".to_string())
    } else if !writable(folder) {
        Some("The output folder is not writable.".to_string())
    } else {
        None
    }
}

fn unique_output_path(folder: &Path, default_name: &str) -> PathBuf {
    let candidate = folder.join(default_name);
    if !candidate.exists() {
        return candidate;
    }

    let name = Path::new(default_name);
    let stem = name
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(default_name);
    let extension = name.extension().and_then(|extension| extension.to_str());
    let mut index = 2u64;
    loop {
        let file_name = match extension {
            Some(extension) => format!("{stem} ({index}).{extension}"),
            None => format!("{stem} ({index})"),
        };
        let candidate = folder.join(file_name);
        if !candidate.exists() {
            // Resolve collisions here; a file appearing between resolve and
            // write is accepted as a tiny race because default names include
            // timestamps and the write paths remain guarded by their own checks.
            return candidate;
        }
        index += 1;
    }
}

fn resolve_file_output_with(
    settings: &OutputSettings,
    files: &[InputFile],
    default_name: &str,
    force_dialog: bool,
    writable: &dyn Fn(&Path) -> bool,
) -> OutputResolution {
    if force_dialog || settings.save_location == SaveLocation::Ask {
        return OutputResolution::Dialog {
            fallback_reason: None,
        };
    }

    let folder = match settings.save_location {
        SaveLocation::Ask => unreachable!(),
        SaveLocation::SourceFolder => {
            let Some(parent) = files.first().and_then(|file| file.path.parent()) else {
                return OutputResolution::Dialog {
                    fallback_reason: Some(
                        "The source folder could not be determined.".to_string(),
                    ),
                };
            };
            parent.to_path_buf()
        }
        SaveLocation::FixedFolder => {
            let Some(folder) = settings.fixed_folder.as_ref() else {
                return OutputResolution::Dialog {
                    fallback_reason: Some("No fixed output folder is set.".to_string()),
                };
            };
            folder.clone()
        }
    };

    if let Some(reason) = folder_problem(&folder, writable) {
        return OutputResolution::Dialog {
            fallback_reason: Some(reason),
        };
    }

    OutputResolution::Resolved(unique_output_path(&folder, default_name))
}

fn resolve_file_output(
    settings: &OutputSettings,
    files: &[InputFile],
    default_name: &str,
    force_dialog: bool,
) -> OutputResolution {
    resolve_file_output_with(settings, files, default_name, force_dialog, &|folder| {
        NamedTempFile::new_in(folder).is_ok()
    })
}

fn resolve_directory_output_with(
    settings: &OutputSettings,
    source: &Path,
    force_dialog: bool,
    writable: &dyn Fn(&Path) -> bool,
) -> OutputResolution {
    if force_dialog || settings.save_location == SaveLocation::Ask {
        return OutputResolution::Dialog {
            fallback_reason: None,
        };
    }

    let folder = match settings.save_location {
        SaveLocation::Ask => unreachable!(),
        SaveLocation::SourceFolder => match source.parent() {
            Some(parent) => parent.to_path_buf(),
            None => {
                return OutputResolution::Dialog {
                    fallback_reason: Some(
                        "The source folder could not be determined.".to_string(),
                    ),
                };
            }
        },
        SaveLocation::FixedFolder => match settings.fixed_folder.as_ref() {
            Some(folder) => folder.clone(),
            None => {
                return OutputResolution::Dialog {
                    fallback_reason: Some("No fixed output folder is set.".to_string()),
                };
            }
        },
    };

    if let Some(reason) = folder_problem(&folder, writable) {
        return OutputResolution::Dialog {
            fallback_reason: Some(reason),
        };
    }

    OutputResolution::Resolved(folder)
}

fn resolve_directory_output(
    settings: &OutputSettings,
    source: &Path,
    force_dialog: bool,
) -> OutputResolution {
    resolve_directory_output_with(settings, source, force_dialog, &|folder| {
        NamedTempFile::new_in(folder).is_ok()
    })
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
    force_dialog: Option<bool>,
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
    let output_settings = app.state::<SettingsState>().get().output;
    let resolution = resolve_file_output(
        &output_settings,
        &files,
        &default_name,
        force_dialog.unwrap_or(false),
    );
    let fallback_reason = match resolution {
        OutputResolution::Resolved(path) => {
            let (name, directory) = file_name_and_directory(&path);
            clear_outputs(&state);
            if let Ok(mut output_path) = state.output_path.lock() {
                *output_path = Some(path);
            }
            return Ok(Some(OutputInfo {
                name,
                directory,
                fallback_reason: None,
            }));
        }
        OutputResolution::Dialog { fallback_reason } => fallback_reason,
    };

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

    Ok(Some(OutputInfo {
        name,
        directory,
        fallback_reason,
    }))
}

#[tauri::command]
pub(crate) async fn choose_output_directory(
    app: AppHandle,
    window: WebviewWindow,
    force_dialog: Option<bool>,
) -> Result<Option<OutputDirectoryInfo>, String> {
    let source_path = split_input_path(&app)?;
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;
    let output_settings = app.state::<SettingsState>().get().output;
    let resolution = resolve_directory_output(
        &output_settings,
        &source_path,
        force_dialog.unwrap_or(false),
    );
    let fallback_reason = match resolution {
        OutputResolution::Resolved(path) => {
            clear_outputs(&state);
            if let Ok(mut split_output_dir) = state.split_output_dir.lock() {
                *split_output_dir = Some(path.clone());
            }
            return Ok(Some(OutputDirectoryInfo {
                directory: path.display().to_string(),
                fallback_reason: None,
            }));
        }
        OutputResolution::Dialog { fallback_reason } => fallback_reason,
    };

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
        fallback_reason,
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
    let state = app.state::<InputState>();
    let path = state
        .last_output_directory
        .lock()
        .map(|directory| directory.clone())
        .unwrap_or(None)
        .map(Ok)
        .unwrap_or_else(|| last_output_path(&state))?;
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
    fn file_input(path: std::path::PathBuf) -> crate::input::InputFile {
        crate::input::InputFile {
            id: 1,
            name: "photo.png".to_string(),
            extension: Some("png".to_string()),
            kind: "PNG image".to_string(),
            size: None,
            is_directory: false,
            path,
        }
    }

    fn output_settings(
        save_location: crate::settings::model::SaveLocation,
        fixed_folder: Option<std::path::PathBuf>,
    ) -> crate::settings::model::OutputSettings {
        crate::settings::model::OutputSettings {
            save_location,
            fixed_folder,
            after_save: crate::settings::model::AfterSave::Nothing,
        }
    }

    #[test]
    fn ask_mode_always_uses_the_dialog() {
        let dir = tempfile::tempdir().unwrap();
        let input = file_input(dir.path().join("photo.png"));
        let settings = output_settings(crate::settings::model::SaveLocation::Ask, None);
        assert_eq!(
            super::resolve_file_output(&settings, &[input], "out.png", false),
            super::OutputResolution::Dialog {
                fallback_reason: None
            }
        );
        assert_eq!(
            super::resolve_directory_output(&settings, &dir.path().join("doc.pdf"), false),
            super::OutputResolution::Dialog {
                fallback_reason: None
            }
        );
    }

    #[test]
    fn source_and_fixed_folders_resolve_without_dialogs() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("source");
        let fixed = dir.path().join("fixed");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&fixed).unwrap();
        let input = file_input(source.join("photo.png"));

        let source_settings =
            output_settings(crate::settings::model::SaveLocation::SourceFolder, None);
        assert_eq!(
            super::resolve_file_output(&source_settings, std::slice::from_ref(&input), "out.png", false),
            super::OutputResolution::Resolved(source.join("out.png"))
        );
        assert_eq!(
            super::resolve_directory_output(
                &source_settings,
                &source.join("document.pdf"),
                false
            ),
            super::OutputResolution::Resolved(source)
        );

        let fixed_settings = output_settings(
            crate::settings::model::SaveLocation::FixedFolder,
            Some(fixed.clone()),
        );
        assert_eq!(
            super::resolve_file_output(&fixed_settings, &[input], "out.png", false),
            super::OutputResolution::Resolved(fixed.join("out.png"))
        );
        assert_eq!(
            super::resolve_directory_output(
                &fixed_settings,
                &dir.path().join("source/document.pdf"),
                false
            ),
            super::OutputResolution::Resolved(fixed)
        );
    }

    #[test]
    fn collisions_get_numbered_suffixes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("out.png"), b"1").unwrap();
        assert_eq!(
            super::unique_output_path(dir.path(), "out.png"),
            dir.path().join("out (2).png")
        );
        std::fs::write(dir.path().join("out (2).png"), b"2").unwrap();
        assert_eq!(
            super::unique_output_path(dir.path(), "out.png"),
            dir.path().join("out (3).png")
        );
    }

    #[test]
    fn unusable_folders_fall_back_with_reasons() {
        let dir = tempfile::tempdir().unwrap();
        let input = file_input(dir.path().join("photo.png"));
        let missing = dir.path().join("missing");
        let file_not_folder = dir.path().join("not-a-folder");
        std::fs::write(&file_not_folder, b"x").unwrap();
        let real_folder = dir.path().join("real");
        std::fs::create_dir_all(&real_folder).unwrap();

        let missing_settings = output_settings(
            crate::settings::model::SaveLocation::FixedFolder,
            Some(missing),
        );
        assert_eq!(
            super::resolve_file_output(&missing_settings, std::slice::from_ref(&input), "out.png", false),
            super::OutputResolution::Dialog {
                fallback_reason: Some("The output folder does not exist.".to_string())
            }
        );
        let not_folder_settings = output_settings(
            crate::settings::model::SaveLocation::FixedFolder,
            Some(file_not_folder),
        );
        assert_eq!(
            super::resolve_file_output(&not_folder_settings, std::slice::from_ref(&input), "out.png", false),
            super::OutputResolution::Dialog {
                fallback_reason: Some("The output folder is not a directory.".to_string())
            }
        );
        let read_only_settings = output_settings(
            crate::settings::model::SaveLocation::FixedFolder,
            Some(real_folder.clone()),
        );
        assert_eq!(
            super::resolve_file_output_with(
                &read_only_settings,
                &[input],
                "out.png",
                false,
                &|_| false
            ),
            super::OutputResolution::Dialog {
                fallback_reason: Some("The output folder is not writable.".to_string())
            }
        );
        assert_eq!(
            super::resolve_directory_output_with(
                &read_only_settings,
                &dir.path().join("document.pdf"),
                false,
                &|_| false
            ),
            super::OutputResolution::Dialog {
                fallback_reason: Some("The output folder is not writable.".to_string())
            }
        );
    }

    #[test]
    fn force_dialog_overrides_non_ask_settings() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("fixed")).unwrap();
        let input = file_input(dir.path().join("photo.png"));
        let settings = output_settings(
            crate::settings::model::SaveLocation::FixedFolder,
            Some(dir.path().join("fixed")),
        );
        assert_eq!(
            super::resolve_file_output(&settings, &[input], "out.png", true),
            super::OutputResolution::Dialog {
                fallback_reason: None
            }
        );
        assert_eq!(
            super::resolve_directory_output(
                &settings,
                &dir.path().join("document.pdf"),
                true
            ),
            super::OutputResolution::Dialog {
                fallback_reason: None
            }
        );
    }

}
