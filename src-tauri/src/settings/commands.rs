use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tempfile::NamedTempFile;

use super::model::{AfterSave, SaveLocation, Settings};
use super::store::SettingsState;
use crate::input::{InputState, ensure_not_converting, run_picker};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsResponse {
    #[serde(flatten)]
    pub(crate) settings: Settings,
    pub(crate) fixed_folder_available: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct OutputSettingsPatch {
    pub(crate) save_location: Option<SaveLocation>,
    pub(crate) after_save: Option<AfterSave>,
}

pub(crate) fn apply_output_patch(
    settings: &Settings,
    patch: OutputSettingsPatch,
) -> Result<Settings, String> {
    let mut next = settings.clone();
    if let Some(save_location) = patch.save_location {
        if save_location == SaveLocation::FixedFolder && next.output.fixed_folder.is_none() {
            return Err("Choose a fixed output folder first.".to_string());
        }
        next.output.save_location = save_location;
    }
    if let Some(after_save) = patch.after_save {
        next.output.after_save = after_save;
    }
    Ok(next)
}

pub(crate) fn fixed_folder_available(settings: &Settings) -> bool {
    settings
        .output
        .fixed_folder
        .as_ref()
        .is_some_and(|folder| folder.is_dir())
}

fn response_for(settings: Settings) -> SettingsResponse {
    SettingsResponse {
        fixed_folder_available: fixed_folder_available(&settings),
        settings,
    }
}

#[tauri::command]
pub(crate) fn get_settings(app: AppHandle) -> SettingsResponse {
    let state = app.state::<SettingsState>();
    let settings = state.get();
    response_for(settings)
}

#[tauri::command]
pub(crate) fn update_output_settings(
    app: AppHandle,
    patch: OutputSettingsPatch,
) -> Result<SettingsResponse, String> {
    let state = app.state::<SettingsState>();
    let settings = state.update_with(|current| apply_output_patch(current, patch))?;
    let response = response_for(settings);
    let _ = app.emit("settings-changed", &response);
    Ok(response)
}

#[tauri::command]
pub(crate) async fn choose_fixed_output_folder(
    app: AppHandle,
    window: WebviewWindow,
) -> Result<Option<SettingsResponse>, String> {
    ensure_not_converting(&app.state::<InputState>())?;
    let dialog_app = app.clone();
    let picked = run_picker(&app, move |sender| {
        let dialog = dialog_app
            .dialog()
            .file()
            .set_title("Choose output folder")
            .set_parent(&window);
        dialog.pick_folder(move |path| {
            let _ = sender.send(path);
        });
    })
    .await?;
    let Some(folder) = picked else {
        return Ok(None);
    };

    let path = folder.into_path().map_err(|error| error.to_string())?;
    if !path.is_dir() {
        return Err("Choose an existing folder.".to_string());
    }
    if !folder_is_writable(&path) {
        return Err("This folder is not writable.".to_string());
    }

    let state = app.state::<SettingsState>();
    let settings = state.update_with(|current| {
        let mut next = current.clone();
        next.output.fixed_folder = Some(path.clone());
        next.output.save_location = SaveLocation::FixedFolder;
        Ok(next)
    })?;
    let response = response_for(settings);
    let _ = app.emit("settings-changed", &response);
    Ok(Some(response))
}

pub(crate) fn folder_is_writable(folder: &Path) -> bool {
    NamedTempFile::new_in(folder).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::model::OutputSettings;
    use serde_json::json;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn patch_cannot_set_folder_path_and_handles_fields() {
        let dir = tempdir().unwrap();
        let fixed = dir.path().join("fixed");
        fs::create_dir(&fixed).unwrap();

        let patch: OutputSettingsPatch = serde_json::from_value(json!({
            "afterSave": "reveal",
            "fixedFolder": dir.path().join("other").display().to_string(),
            "saveLocation": "fixedFolder"
        }))
        .unwrap();
        assert_eq!(patch.save_location, Some(SaveLocation::FixedFolder));
        assert_eq!(patch.after_save, Some(AfterSave::Reveal));

        let mut current = Settings::default();
        current.output.fixed_folder = Some(fixed.clone());
        let updated = apply_output_patch(&current, patch).unwrap();
        assert_eq!(updated.output.fixed_folder, Some(fixed));
        assert_eq!(updated.output.save_location, SaveLocation::FixedFolder);
        assert_eq!(updated.output.after_save, AfterSave::Reveal);
    }

    #[test]
    fn fixed_folder_patch_is_rejected_without_a_folder() {
        let settings = Settings::default();
        let patch = OutputSettingsPatch {
            save_location: Some(SaveLocation::FixedFolder),
            after_save: None,
        };
        assert!(apply_output_patch(&settings, patch).is_err());
    }

    #[test]
    fn availability_only_checks_directory_without_writing() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("existing.txt"), b"keep").unwrap();
        let settings = Settings {
            output: OutputSettings {
                fixed_folder: Some(dir.path().to_path_buf()),
                ..OutputSettings::default()
            },
            ..Settings::default()
        };
        assert!(fixed_folder_available(&settings));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert!(fs::read(dir.path().join("existing.txt")).is_ok());
    }

    #[test]
    fn writability_probe_uses_self_deleting_temp_file() {
        let dir = tempdir().unwrap();
        assert!(folder_is_writable(dir.path()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
