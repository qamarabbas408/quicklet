use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use tempfile::NamedTempFile;

use super::model::{Settings, migrate};

pub(crate) struct SettingsState {
    path: PathBuf,
    settings: RwLock<Settings>,
}

impl SettingsState {
    pub(crate) fn new(path: PathBuf) -> Self {
        let settings = load_settings(&path);
        Self {
            path,
            settings: RwLock::new(settings),
        }
    }

    pub(crate) fn get(&self) -> Settings {
        self.settings
            .read()
            .map(|settings| settings.clone())
            .unwrap_or_default()
    }

    pub(crate) fn update_with<F>(&self, update: F) -> Result<Settings, String>
    where
        F: FnOnce(&Settings) -> Result<Settings, String>,
    {
        let mut current = self
            .settings
            .write()
            .map_err(|_| "Settings are unavailable.".to_string())?;
        let next = update(&current)?;
        save_settings(&self.path, &next)?;
        *current = next.clone();
        Ok(next)
    }
}

pub(crate) fn manage(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::Manager;

    let config_dir = app.path().app_config_dir()?;
    app.manage(SettingsState::new(config_dir.join("settings.json")));
    Ok(())
}

fn load_settings(path: &Path) -> Settings {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Settings::default();
        }
        Err(_) => return Settings::default(),
    };

    let value: serde_json::Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => return backup_and_default(path),
    };

    let version = value.get("version").and_then(serde_json::Value::as_u64);
    if version.is_some_and(|version| version > 1) {
        return Settings::default();
    }

    if serde_json::from_value::<Settings>(value.clone()).is_err() {
        return backup_and_default(path);
    }

    migrate(value)
}

fn backup_and_default(path: &Path) -> Settings {
    let backup = path.with_extension("json.bak");
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(path, backup);
    Settings::default()
}

pub(crate) fn save_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create the settings folder: {error}"))?;

    let mut temp = NamedTempFile::new_in(parent)
        .map_err(|error| format!("Could not create a temporary settings file: {error}"))?;
    let bytes = serde_json::to_vec_pretty(settings)
        .map_err(|error| format!("Could not serialize settings: {error}"))?;
    temp.write_all(&bytes)
        .map_err(|error| format!("Could not write settings: {error}"))?;
    temp.as_file()
        .sync_all()
        .map_err(|error| format!("Could not flush settings: {error}"))?;
    temp.persist(path)
        .map_err(|error| format!("Could not save settings: {}", error.error))?;
    if let Ok(directory) = fs::File::open(parent) {
        let _ = directory.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::model::{AfterSave, SaveLocation};
    use tempfile::tempdir;

    #[test]
    fn missing_file_uses_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let state = SettingsState::new(path.clone());
        assert_eq!(state.get(), Settings::default());
        assert!(!path.exists());
    }

    #[test]
    fn save_and_reload_round_trip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let state = SettingsState::new(path.clone());
        let mut expected = Settings::default();
        expected.output.save_location = SaveLocation::FixedFolder;
        expected.output.fixed_folder = Some(dir.path().join("out"));
        expected.output.after_save = AfterSave::Reveal;

        state.update_with(|_| Ok(expected.clone())).unwrap();
        let reloaded = SettingsState::new(path);
        assert_eq!(reloaded.get(), expected);
    }

    #[test]
    fn corrupt_file_creates_backup_and_uses_defaults() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, b"{not json").unwrap();
        let state = SettingsState::new(path.clone());
        assert_eq!(state.get(), Settings::default());
        assert!(!path.exists());
        assert_eq!(fs::read(path.with_extension("json.bak")).unwrap(), b"{not json");
    }

    #[test]
    fn newer_version_is_left_untouched() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let original = br#"{"version": 2, "output": {"saveLocation": "sourceFolder"}}"#;
        fs::write(&path, original).unwrap();
        let state = SettingsState::new(path.clone());
        assert_eq!(state.get(), Settings::default());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!path.with_extension("json.bak").exists());
    }

    #[test]
    fn atomic_write_leaves_no_temporary_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save_settings(&path, &Settings::default()).unwrap();
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("settings.json")]);
    }
}
