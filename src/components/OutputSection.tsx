import { useState } from "react";
import type {
  AfterSave,
  OutputSettingsPatch,
  SaveLocation,
  SettingsResponse,
} from "../lib/settings";

type OutputSectionProps = {
  settings: SettingsResponse;
  onUpdate: (patch: OutputSettingsPatch) => Promise<unknown>;
  onChooseFixedFolder: () => Promise<SettingsResponse | null>;
};

function shortenMiddle(path: string, maxLength = 44) {
  if (path.length <= maxLength) return path;
  const keep = Math.floor((maxLength - 1) / 2);
  return `${path.slice(0, keep)}…${path.slice(-keep)}`;
}

export function OutputSection({
  settings,
  onUpdate,
  onChooseFixedFolder,
}: OutputSectionProps) {
  const [error, setError] = useState<string | null>(null);
  const [isChoosing, setIsChoosing] = useState(false);
  const { output, fixedFolderAvailable } = settings;
  const isMac = /Mac/i.test(navigator.userAgent);
  const showUnavailable =
    output.fixedFolder !== null && !fixedFolderAvailable;

  const applyPatch = async (patch: OutputSettingsPatch) => {
    setError(null);
    try {
      await onUpdate(patch);
    } catch (caught) {
      setError(String(caught));
    }
  };

  const chooseFolder = async () => {
    setError(null);
    setIsChoosing(true);
    try {
      await onChooseFixedFolder();
    } catch (caught) {
      setError(String(caught));
    } finally {
      setIsChoosing(false);
    }
  };

  const chooseSaveLocation = async (location: SaveLocation) => {
    if (location === "fixedFolder" && output.fixedFolder === null) {
      await chooseFolder();
      return;
    }
    await applyPatch({ saveLocation: location });
  };

  const afterSaveOptions: Array<{ id: AfterSave; label: string }> = [
    { id: "nothing", label: "Do nothing" },
    { id: "reveal", label: isMac ? "Show in Finder" : "Show in Explorer" },
    { id: "open", label: "Open the file" },
  ];

  return (
    <div className="flex flex-col gap-3">
      <fieldset className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
        <legend className="px-1 text-[10px] uppercase tracking-wide text-white/35">
          Where to save
        </legend>
        <div className="mt-1 flex flex-col gap-2">
          <label className="flex cursor-pointer items-start gap-2 text-xs text-white/85">
            <input
              type="radio"
              name="save-location"
              value="ask"
              checked={output.saveLocation === "ask"}
              onChange={() => void chooseSaveLocation("ask")}
              className="mt-0.5 accent-emerald-300"
            />
            <span>
              <span className="block">Ask every time</span>
              <span className="mt-0.5 block text-[10px] text-white/40">
                Choose a destination each time you save
              </span>
            </span>
          </label>
          <label className="flex cursor-pointer items-start gap-2 text-xs text-white/85">
            <input
              type="radio"
              name="save-location"
              value="sourceFolder"
              checked={output.saveLocation === "sourceFolder"}
              onChange={() => void chooseSaveLocation("sourceFolder")}
              className="mt-0.5 accent-emerald-300"
            />
            <span>
              <span className="block">Same folder as the original</span>
              <span className="mt-0.5 block text-[10px] text-white/40">
                Save next to the input file
              </span>
            </span>
          </label>
          <label className="flex cursor-pointer items-start gap-2 text-xs text-white/85">
            <input
              type="radio"
              name="save-location"
              value="fixedFolder"
              checked={output.saveLocation === "fixedFolder"}
              onChange={() => void chooseSaveLocation("fixedFolder")}
              className="mt-0.5 accent-emerald-300"
            />
            <span className="min-w-0 flex-1">
              <span className="block">Always this folder</span>
              {output.fixedFolder && (
                <span
                  className="mt-0.5 block truncate text-[10px] text-white/45"
                  title={output.fixedFolder}
                >
                  {shortenMiddle(output.fixedFolder)}
                </span>
              )}
            </span>
          </label>
          <div className="flex items-center justify-between gap-3 rounded-lg border border-white/10 bg-white/[0.02] px-2.5 py-2">
            <span className="min-w-0 truncate text-[10px] text-white/45">
              {output.fixedFolder
                ? shortenMiddle(output.fixedFolder)
                : "No folder chosen"}
            </span>
            <button
              type="button"
              disabled={isChoosing}
              className="shrink-0 rounded-lg border border-white/15 bg-white/10 px-2.5 py-1.5 text-[11px] font-medium text-white transition-colors hover:bg-white/15 disabled:opacity-50"
              onClick={() => void chooseFolder()}
            >
              {isChoosing ? "Choosing…" : "Choose…"}
            </button>
          </div>
          {showUnavailable && (
            <p
              role="status"
              className="rounded-lg border border-amber-300/20 bg-amber-300/[0.08] px-2.5 py-2 text-[10px] text-amber-100/90"
            >
              Folder unavailable — Quicklet will ask where to save
            </p>
          )}
        </div>
      </fieldset>

      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
        <p className="text-[10px] uppercase tracking-wide text-white/35">
          After saving
        </p>
        <div className="mt-1.5 grid grid-cols-3 gap-1.5">
          {afterSaveOptions.map((option) => (
            <button
              key={option.id}
              type="button"
              aria-pressed={output.afterSave === option.id}
              className={`rounded-lg border px-2 py-2 text-[11px] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 ${
                output.afterSave === option.id
                  ? "border-white/25 bg-white/15 text-white"
                  : "border-white/10 bg-white/[0.03] text-white/60 hover:bg-white/10 hover:text-white"
              }`}
              onClick={() => void applyPatch({ afterSave: option.id })}
            >
              {option.label}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <p
          role="alert"
          className="text-[11px] break-words text-red-300/90 [overflow-wrap:anywhere]"
        >
          {error}
        </p>
      )}
    </div>
  );
}
