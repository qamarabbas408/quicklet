use std::path::PathBuf;

use serde::{Deserialize, Serialize};

fn default_version() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Settings {
    #[serde(default = "default_version")]
    pub(crate) version: u32,
    #[serde(default)]
    pub(crate) output: OutputSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: default_version(),
            output: OutputSettings::default(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct OutputSettings {
    #[serde(default)]
    pub(crate) save_location: SaveLocation,
    #[serde(default)]
    pub(crate) fixed_folder: Option<PathBuf>,
    #[serde(default)]
    pub(crate) after_save: AfterSave,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SaveLocation {
    #[default]
    Ask,
    SourceFolder,
    FixedFolder,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AfterSave {
    #[default]
    Nothing,
    Reveal,
    Open,
}

pub(crate) fn migrate(raw: serde_json::Value) -> Settings {
    serde_json::from_value(raw).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_use_expected_values() {
        let settings = Settings::default();
        assert_eq!(settings.version, 1);
        assert_eq!(settings.output.save_location, SaveLocation::Ask);
        assert_eq!(settings.output.fixed_folder, None);
        assert_eq!(settings.output.after_save, AfterSave::Nothing);
    }

    #[test]
    fn missing_and_unknown_fields_fall_back_to_defaults() {
        let settings: Settings = serde_json::from_value(json!({
            "output": {
                "saveLocation": "fixedFolder",
                "fixedFolder": "/tmp/quicklet-output",
                "unknown": true
            },
            "future": "ignored"
        }))
        .expect("settings should deserialize");

        assert_eq!(settings.version, 1);
        assert_eq!(settings.output.save_location, SaveLocation::FixedFolder);
        assert_eq!(
            settings.output.fixed_folder,
            Some(PathBuf::from("/tmp/quicklet-output"))
        );
        assert_eq!(settings.output.after_save, AfterSave::Nothing);
    }

    #[test]
    fn serialize_default_settings_json() {
        let json = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(
            json,
            json!({
                "version": 1,
                "output": {
                    "saveLocation": "ask",
                    "fixedFolder": null,
                    "afterSave": "nothing"
                }
            })
        );
    }
}
