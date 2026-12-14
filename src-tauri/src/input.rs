use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[cfg(test)]
use crate::actions::{MAX_INPUT_FILES, category_actions};
use crate::actions::{
    accepts_folders, extension_is_allowed, filter_for_action, max_files_for_action,
};
#[cfg(test)]
use crate::output::archive_default_name;
use crate::output::clear_outputs;
use crate::{MENU_WINDOW_LABEL, focus_menu, note_menu_shown};

#[derive(Default)]
pub(crate) struct InputState {
    pub(crate) next_id: Mutex<u64>,
    pub(crate) action_id: Mutex<Option<String>>,
    pub(crate) files: Mutex<Vec<InputFile>>,
    pub(crate) output_path: Mutex<Option<PathBuf>>,
    pub(crate) split_output_dir: Mutex<Option<PathBuf>>,
    pub(crate) last_output: Mutex<Option<PathBuf>>,
    pub(crate) last_output_directory: Mutex<Option<PathBuf>>,
    pub(crate) dialog_open: AtomicBool,
    pub(crate) drop_mode: AtomicBool,
    pub(crate) conversion_in_progress: AtomicBool,
}

pub(crate) fn ensure_not_converting(state: &InputState) -> Result<(), String> {
    if state.conversion_in_progress.load(Ordering::SeqCst) {
        Err("A conversion is already running.".to_string())
    } else {
        Ok(())
    }
}

pub(crate) const UNAVAILABLE_ACTION: &str = "This action is not available yet.";

pub(crate) fn selected_action(state: &InputState) -> Result<String, String> {
    state
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None)
        .ok_or_else(|| "Choose an action first.".to_string())
}

pub(crate) fn selected_files(state: &InputState) -> Vec<InputFile> {
    state
        .files
        .lock()
        .map(|files| files.clone())
        .unwrap_or_default()
}

pub(crate) fn selected_output(state: &InputState) -> Result<PathBuf, String> {
    state
        .output_path
        .lock()
        .map(|output| output.clone())
        .unwrap_or(None)
        .ok_or_else(|| "Choose an output destination first.".to_string())
}

/// Returns the selected files when `action_id` is the active action and no
/// conversion is running.
pub(crate) fn action_files(app: &AppHandle, action_id: &str) -> Result<Vec<InputFile>, String> {
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;
    if selected_action(&state)? != action_id {
        return Err(UNAVAILABLE_ACTION.to_string());
    }
    Ok(selected_files(&state))
}

pub(crate) fn single_input_path(
    app: &AppHandle,
    action_id: &str,
    count_error: &str,
) -> Result<PathBuf, String> {
    match action_files(app, action_id)?.as_slice() {
        [file] => Ok(file.path.clone()),
        _ => Err(count_error.to_string()),
    }
}

pub(crate) fn input_paths(files: &[InputFile]) -> Vec<PathBuf> {
    files.iter().map(|file| file.path.clone()).collect()
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InputFile {
    pub(crate) id: u64,
    pub(crate) name: String,
    pub(crate) extension: Option<String>,
    pub(crate) kind: String,
    pub(crate) size: Option<u64>,
    pub(crate) is_directory: bool,
    #[serde(skip)]
    #[allow(dead_code)]
    pub(crate) path: PathBuf,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InputSelection {
    pub(crate) action_id: String,
    pub(crate) files: Vec<InputFile>,
    pub(crate) limit: usize,
    pub(crate) duplicates: usize,
    pub(crate) limit_skipped: usize,
    pub(crate) rejected: usize,
    pub(crate) accepts_folders: bool,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DragState {
    pub(crate) active: bool,
    pub(crate) count: usize,
}

pub(crate) struct IngestOutcome {
    pub(crate) selection: InputSelection,
    pub(crate) accepted: usize,
}

pub(crate) async fn run_picker<T, F>(app: &AppHandle, pick: F) -> Result<Option<T>, String>
where
    T: Send + 'static,
    F: FnOnce(std::sync::mpsc::Sender<Option<T>>) + Send + 'static,
{
    app.state::<InputState>()
        .dialog_open
        .store(true, Ordering::SeqCst);

    let (sender, receiver) = std::sync::mpsc::channel();
    pick(sender);

    let received =
        tauri::async_runtime::spawn_blocking(move || receiver.recv().ok().flatten()).await;

    app.state::<InputState>()
        .dialog_open
        .store(false, Ordering::SeqCst);
    note_menu_shown(app);

    received.map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn pick_input_files(
    app: AppHandle,
    window: WebviewWindow,
    append: bool,
) -> Result<Option<InputSelection>, String> {
    ensure_not_converting(&app.state::<InputState>())?;

    let action_id = app
        .state::<InputState>()
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None)
        .ok_or_else(|| "Choose an action first.".to_string())?;

    if append {
        let current_count = app
            .state::<InputState>()
            .files
            .lock()
            .map(|files| files.len())
            .unwrap_or(0);
        let limit = max_files_for_action(&action_id);
        if current_count >= limit {
            return Err(format!(
                "Maximum of {limit} {} reached. Remove a file first.",
                if limit == 1 { "file" } else { "files" }
            ));
        }
    }

    let filter = filter_for_action(&action_id);
    let dialog_app = app.clone();
    let picked = run_picker(&app, move |sender| {
        let mut dialog = dialog_app
            .dialog()
            .file()
            .set_title("Select files")
            .set_parent(&window);

        if let Some((name, extensions)) = filter {
            dialog = dialog.add_filter(name, extensions);
        }

        dialog.pick_files(move |paths| {
            let _ = sender.send(paths);
        });
    })
    .await?;
    let Some(file_paths) = picked else {
        return Ok(None);
    };
    if file_paths.is_empty() {
        return Ok(None);
    }

    let paths: Vec<PathBuf> = file_paths
        .into_iter()
        .filter_map(|path| path.into_path().ok())
        .collect();
    if paths.is_empty() {
        return Ok(None);
    }

    let state = app.state::<InputState>();
    let outcome = ingest_paths(&state, &action_id, paths, append);

    if !append && outcome.accepted == 0 {
        return Err("No readable files were selected.".to_string());
    }

    Ok(Some(outcome.selection))
}

#[tauri::command]
pub(crate) async fn pick_input_folder(
    app: AppHandle,
    window: WebviewWindow,
    append: bool,
) -> Result<Option<InputSelection>, String> {
    ensure_not_converting(&app.state::<InputState>())?;

    let action_id = app
        .state::<InputState>()
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None)
        .ok_or_else(|| "Choose an action first.".to_string())?;
    if !accepts_folders(&action_id) {
        return Err("This action does not accept folders.".to_string());
    }

    if append {
        let current_count = app
            .state::<InputState>()
            .files
            .lock()
            .map(|files| files.len())
            .unwrap_or(0);
        let limit = max_files_for_action(&action_id);
        if current_count >= limit {
            return Err(format!(
                "Maximum of {limit} items reached. Remove an item first."
            ));
        }
    }

    let dialog_app = app.clone();
    let picked = run_picker(&app, move |sender| {
        let dialog = dialog_app
            .dialog()
            .file()
            .set_title("Select folder")
            .set_parent(&window);

        dialog.pick_folder(move |path| {
            let _ = sender.send(path);
        });
    })
    .await?;
    let Some(path) = picked else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|error| error.to_string())?;

    let state = app.state::<InputState>();
    let outcome = ingest_paths(&state, &action_id, vec![path], append);
    if !append && outcome.accepted == 0 {
        return Err("No readable folder was selected.".to_string());
    }
    Ok(Some(outcome.selection))
}

#[tauri::command]
pub(crate) fn set_drop_mode(app: AppHandle, active: bool) -> Result<(), String> {
    if active {
        ensure_not_converting(&app.state::<InputState>())?;
    }

    app.state::<InputState>()
        .drop_mode
        .store(active, Ordering::SeqCst);

    if !active {
        note_menu_shown(&app);
    }

    Ok(())
}

#[tauri::command]
pub(crate) fn get_input(app: AppHandle) -> InputSelection {
    input_snapshot(&app.state::<InputState>())
}

#[tauri::command]
pub(crate) fn reorder_input(app: AppHandle, ids: Vec<u64>) -> Result<InputSelection, String> {
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;
    let mut files = state
        .files
        .lock()
        .map_err(|_| "Input state is unavailable.".to_string())?;
    let mut by_id: HashMap<u64, InputFile> = files.drain(..).map(|file| (file.id, file)).collect();
    let mut ordered = Vec::with_capacity(by_id.len());

    for id in ids {
        if let Some(file) = by_id.remove(&id) {
            ordered.push(file);
        }
    }

    let mut remaining: Vec<InputFile> = by_id.into_values().collect();
    remaining.sort_by_key(|file| file.id);
    ordered.extend(remaining);
    *files = ordered;
    drop(files);

    Ok(input_snapshot(&state))
}

pub(crate) fn ingest_paths(
    state: &InputState,
    action_id: &str,
    paths: Vec<PathBuf>,
    append: bool,
) -> IngestOutcome {
    let existing = if append {
        state
            .files
            .lock()
            .map(|files| files.clone())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let limit = max_files_for_action(action_id);
    let capacity = if append {
        limit.saturating_sub(existing.len())
    } else {
        limit
    };

    let mut next_id = state.next_id.lock().map(|id| *id).unwrap_or(0);
    let mut new_files: Vec<InputFile> = Vec::new();
    let mut duplicates: usize = 0;
    let mut limit_skipped: usize = 0;
    let mut rejected: usize = 0;

    for path in paths {
        let metadata = std::fs::metadata(&path).ok();
        let is_directory = metadata
            .as_ref()
            .map(|metadata| metadata.is_dir())
            .unwrap_or(false);

        if is_directory && !accepts_folders(action_id) {
            rejected += 1;
            continue;
        }

        let extension = path
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase());
        if is_directory {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            if existing.iter().any(|file| file.path == path)
                || new_files.iter().any(|file| file.path == path)
            {
                duplicates += 1;
                continue;
            }
            if new_files.len() >= capacity {
                limit_skipped += 1;
                continue;
            }
            let id = next_id;
            next_id += 1;
            new_files.push(InputFile {
                id,
                name,
                kind: "Folder".to_string(),
                extension: None,
                size: None,
                is_directory: true,
                path,
            });
            continue;
        }

        if !extension_is_allowed(action_id, extension.as_deref()) {
            rejected += 1;
            continue;
        }

        if existing.iter().any(|file| file.path == path)
            || new_files.iter().any(|file| file.path == path)
        {
            duplicates += 1;
            continue;
        }

        if new_files.len() >= capacity {
            limit_skipped += 1;
            continue;
        }

        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let size = metadata.map(|metadata| metadata.len());
        let id = next_id;
        next_id += 1;

        new_files.push(InputFile {
            id,
            name,
            kind: describe_kind(extension.as_deref()),
            extension,
            size,
            is_directory: false,
            path,
        });
    }

    let accepted = new_files.len();

    if append || accepted > 0 {
        if let Ok(mut counter) = state.next_id.lock() {
            *counter = next_id;
        }
        if append {
            if let Ok(mut stored_files) = state.files.lock() {
                stored_files.extend(new_files);
            }
        } else if let Ok(mut stored_files) = state.files.lock() {
            *stored_files = new_files;
        }
        if let Ok(mut stored_action) = state.action_id.lock() {
            *stored_action = Some(action_id.to_string());
        }
        clear_outputs(state);
    }

    let mut selection = input_snapshot(state);
    selection.duplicates = duplicates;
    selection.limit_skipped = limit_skipped;
    selection.rejected = rejected;

    IngestOutcome {
        selection,
        accepted,
    }
}

pub(crate) fn handle_file_drop(app: &AppHandle, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }

    let state = app.state::<InputState>();
    let action_id = state
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None);

    state.drop_mode.store(false, Ordering::SeqCst);

    let Some(action_id) = action_id else {
        if let Some(window) = app.get_webview_window(MENU_WINDOW_LABEL) {
            let _ = window.emit(
                "input-drag",
                DragState {
                    active: false,
                    count: 0,
                },
            );
        }
        return;
    };

    let outcome = ingest_paths(&state, &action_id, paths, true);

    note_menu_shown(app);
    focus_menu(app);

    if let Some(window) = app.get_webview_window(MENU_WINDOW_LABEL) {
        let _ = window.emit("input-updated", &outcome.selection);
        let _ = window.emit(
            "input-drag",
            DragState {
                active: false,
                count: 0,
            },
        );
    }
}

#[tauri::command]
pub(crate) fn remove_input_file(app: AppHandle, id: u64) -> Result<InputSelection, String> {
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;

    if let Ok(mut files) = state.files.lock() {
        files.retain(|file| file.id != id);
    }
    clear_outputs(&state);

    Ok(input_snapshot(&state))
}

#[tauri::command]
pub(crate) fn clear_input(app: AppHandle) -> Result<(), String> {
    let state = app.state::<InputState>();
    ensure_not_converting(&state)?;

    if let Ok(mut files) = state.files.lock() {
        files.clear();
    }
    clear_outputs(&state);

    Ok(())
}

pub(crate) fn input_snapshot(state: &InputState) -> InputSelection {
    let action_id = state
        .action_id
        .lock()
        .map(|action_id| action_id.clone())
        .unwrap_or(None)
        .unwrap_or_default();
    let files = state
        .files
        .lock()
        .map(|files| files.clone())
        .unwrap_or_default();

    let limit = max_files_for_action(&action_id);
    InputSelection {
        action_id: action_id.clone(),
        files,
        limit,
        duplicates: 0,
        limit_skipped: 0,
        rejected: 0,
        accepts_folders: accepts_folders(&action_id),
    }
}

pub(crate) fn clear_input_state(state: &InputState) {
    if state.conversion_in_progress.load(Ordering::SeqCst) {
        return;
    }

    if let Ok(mut files) = state.files.lock() {
        files.clear();
    }
    if let Ok(mut action_id) = state.action_id.lock() {
        *action_id = None;
    }
    clear_outputs(state);
}

pub(crate) fn describe_kind(extension: Option<&str>) -> String {
    match extension {
        Some("png") => "PNG image".to_string(),
        Some("jpg" | "jpeg") => "JPEG image".to_string(),
        Some("webp") => "WebP image".to_string(),
        Some("gif") => "GIF image".to_string(),
        Some("bmp") => "BMP image".to_string(),
        Some("tif" | "tiff") => "TIFF image".to_string(),
        Some("heic") => "HEIC image".to_string(),
        Some("avif") => "AVIF image".to_string(),
        Some("svg") => "SVG image".to_string(),
        Some("pdf") => "PDF document".to_string(),
        Some("doc" | "docx" | "odt" | "rtf") => "Document".to_string(),
        Some("txt" | "md" | "markdown") => "Text document".to_string(),
        Some(extension) => format!("{} file", extension.to_uppercase()),
        None => "File".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{InputState, ensure_not_converting};
    use crate::test_dir;
    use std::sync::atomic::Ordering;

    #[test]
    fn describes_common_file_kinds() {
        assert_eq!(super::describe_kind(Some("png")), "PNG image");
        assert_eq!(super::describe_kind(Some("jpeg")), "JPEG image");
        assert_eq!(super::describe_kind(Some("pdf")), "PDF document");
        assert_eq!(super::describe_kind(Some("xyz")), "XYZ file");
        assert_eq!(super::describe_kind(None), "File");
    }

    #[test]
    fn ingestion_rejects_unsupported_files_and_directories() {
        let dir = test_dir("reject");
        let image = dir.join("photo.png");
        let document = dir.join("document.pdf");
        let folder = dir.join("folder");
        std::fs::write(&image, b"x").expect("image should be written");
        std::fs::write(&document, b"x").expect("document should be written");
        std::fs::create_dir(&folder).expect("folder should be created");

        let state = super::InputState::default();
        let outcome = super::ingest_paths(
            &state,
            "images.convert_to_pdf",
            vec![image.clone(), document, folder],
            false,
        );

        assert_eq!(outcome.accepted, 1);
        assert_eq!(outcome.selection.rejected, 2);
        assert_eq!(outcome.selection.files.len(), 1);
        assert_eq!(outcome.selection.files[0].name, "photo.png");
        assert_eq!(outcome.selection.files[0].kind, "PNG image");

        std::fs::remove_dir_all(dir).expect("test directory should be removed");
    }

    #[test]
    fn busy_guard_rejects_duplicate_conversion_work() {
        let state = InputState::default();
        assert!(ensure_not_converting(&state).is_ok());

        state.conversion_in_progress.store(true, Ordering::SeqCst);
        assert!(matches!(
            ensure_not_converting(&state),
            Err(message) if message == "A conversion is already running."
        ));

        state.conversion_in_progress.store(false, Ordering::SeqCst);
        assert!(ensure_not_converting(&state).is_ok());
    }

    #[test]
    fn archive_actions_and_folder_ingestion_are_enabled() {
        let archive_actions = super::category_actions("compress");
        assert!(
            archive_actions
                .iter()
                .any(|action| action.id == "archive.create_zip" && action.enabled)
        );
        assert!(
            archive_actions
                .iter()
                .any(|action| action.id == "archive.extract" && !action.enabled)
        );
        assert!(super::accepts_folders("archive.create_zip"));
        assert_eq!(super::max_files_for_action("archive.create_zip"), 500);

        let dir = test_dir("archive-ingestion");
        let folder = dir.join("folder");
        let file = dir.join("note.txt");
        std::fs::create_dir(&folder).expect("folder should be created");
        std::fs::write(&file, b"text").expect("file should be written");

        let state = super::InputState::default();
        let outcome = super::ingest_paths(
            &state,
            "archive.create_zip",
            vec![folder.clone(), file.clone()],
            false,
        );

        assert_eq!(outcome.accepted, 2);
        assert_eq!(outcome.selection.limit, 500);
        assert!(outcome.selection.accepts_folders);
        assert!(
            outcome
                .selection
                .files
                .iter()
                .any(|item| item.path == folder && item.is_directory)
        );
        assert!(
            outcome
                .selection
                .files
                .iter()
                .any(|item| item.path == file && !item.is_directory)
        );

        std::fs::remove_dir_all(dir).expect("test directory should be removed");

        let single = vec![super::InputFile {
            id: 1,
            name: "photos".to_string(),
            extension: None,
            kind: "Folder".to_string(),
            size: None,
            is_directory: true,
            path: std::path::PathBuf::from("photos"),
        }];
        use chrono::TimeZone;
        let now = chrono::Local
            .with_ymd_and_hms(2026, 10, 24, 15, 30, 45)
            .single()
            .unwrap();
        assert_eq!(
            super::archive_default_name(&single, now),
            "Quicklet-Create-ZIP-photos-20261024-153045.zip"
        );

        let multiple = vec![single[0].clone(), single[0].clone()];
        assert_eq!(
            super::archive_default_name(&multiple, now),
            "Quicklet-Create-ZIP-Archive-20261024-153045.zip"
        );
    }

    #[test]
    fn split_ingestion_allows_only_one_pdf() {
        let dir = test_dir("split-limit");
        let first = dir.join("first.pdf");
        let second = dir.join("second.pdf");
        std::fs::write(&first, b"x").expect("first PDF should be written");
        std::fs::write(&second, b"x").expect("second PDF should be written");

        let state = super::InputState::default();
        let outcome = super::ingest_paths(
            &state,
            "pdf.split",
            vec![first.clone(), second.clone()],
            false,
        );

        assert_eq!(outcome.accepted, 1);
        assert_eq!(outcome.selection.files.len(), 1);
        assert_eq!(outcome.selection.limit, 1);
        assert_eq!(outcome.selection.limit_skipped, 1);

        let compress_state = super::InputState::default();
        let compress_outcome = super::ingest_paths(
            &compress_state,
            "pdf.compress",
            vec![first.clone(), second.clone()],
            false,
        );
        assert_eq!(compress_outcome.accepted, 1);
        assert_eq!(compress_outcome.selection.limit, 1);
        assert_eq!(compress_outcome.selection.limit_skipped, 1);

        for action in ["pdf.extract_pages", "pdf.delete_pages", "pdf.rotate_pages"] {
            let state = super::InputState::default();
            let outcome =
                super::ingest_paths(&state, action, vec![first.clone(), second.clone()], false);
            assert_eq!(outcome.accepted, 1);
            assert_eq!(outcome.selection.limit, 1);
            assert_eq!(outcome.selection.limit_skipped, 1);
        }

        std::fs::remove_dir_all(dir).expect("test directory should be removed");
    }

    #[test]
    fn ingestion_enforces_limit_and_deduplicates() {
        let dir = test_dir("limit");
        let mut paths = Vec::new();
        for index in 0..10 {
            let path = dir.join(format!("image-{index}.png"));
            std::fs::write(&path, b"x").expect("image should be written");
            paths.push(path);
        }

        let state = super::InputState::default();
        let outcome = super::ingest_paths(&state, "images.convert_to_pdf", paths.clone(), false);

        assert_eq!(outcome.accepted, super::MAX_INPUT_FILES);
        assert_eq!(outcome.selection.files.len(), super::MAX_INPUT_FILES);
        assert_eq!(outcome.selection.limit_skipped, 2);

        let dedupe_state = super::InputState::default();
        let first = super::ingest_paths(
            &dedupe_state,
            "images.convert_to_pdf",
            vec![paths[0].clone(), paths[1].clone()],
            false,
        );
        assert_eq!(first.accepted, 2);

        let second = super::ingest_paths(
            &dedupe_state,
            "images.convert_to_pdf",
            vec![paths[1].clone(), paths[2].clone()],
            true,
        );
        assert_eq!(second.selection.files.len(), 3);
        assert_eq!(second.selection.duplicates, 1);

        std::fs::remove_dir_all(dir).expect("test directory should be removed");
    }
}
