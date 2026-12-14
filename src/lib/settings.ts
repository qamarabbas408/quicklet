import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { IS_TAURI } from "./constants";

export type SaveLocation = "ask" | "sourceFolder" | "fixedFolder";
export type AfterSave = "nothing" | "reveal" | "open";

export type OutputSettings = {
  saveLocation: SaveLocation;
  fixedFolder: string | null;
  afterSave: AfterSave;
};

export type Settings = {
  version: number;
  output: OutputSettings;
};

export type SettingsResponse = Settings & {
  fixedFolderAvailable: boolean;
};

export type OutputSettingsPatch = {
  saveLocation?: SaveLocation;
  afterSave?: AfterSave;
};

export const DEFAULT_SETTINGS: SettingsResponse = {
  version: 1,
  output: {
    saveLocation: "ask",
    fixedFolder: null,
    afterSave: "nothing",
  },
  fixedFolderAvailable: false,
};

export function afterSaveCommand(
  afterSave: AfterSave,
  output: "file" | "directory",
): "reveal_output" | "open_output" | null {
  if (afterSave === "nothing") return null;
  if (afterSave === "reveal") return "reveal_output";
  return output === "directory" ? "reveal_output" : "open_output";
}

export function useSettings() {
  const [settings, setSettings] = useState<SettingsResponse>(DEFAULT_SETTINGS);

  useEffect(() => {
    if (!IS_TAURI) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;

    void invoke<SettingsResponse | null>("get_settings")
      .then((loaded) => {
        if (!disposed && loaded) setSettings(loaded);
      })
      .catch(() => {});

    void listen<SettingsResponse>("settings-changed", (event) => {
      if (!disposed) setSettings(event.payload);
    }).then((stopListening) => {
      if (disposed) stopListening();
      else unlisten = stopListening;
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const updateOutputSettings = useCallback(async (patch: OutputSettingsPatch) => {
    if (!IS_TAURI) return DEFAULT_SETTINGS;
    const next = await invoke<SettingsResponse>("update_output_settings", {
      patch,
    });
    setSettings(next);
    return next;
  }, []);

  const chooseFixedFolder = useCallback(async () => {
    if (!IS_TAURI) return null;
    const next = await invoke<SettingsResponse | null>(
      "choose_fixed_output_folder",
    );
    if (next) setSettings(next);
    return next;
  }, []);

  return { settings, updateOutputSettings, chooseFixedFolder };
}
