import { useState } from "react";
import type {
  OutputSettingsPatch,
  SettingsResponse,
} from "../lib/settings";
import { AboutSection } from "./AboutSection";
import { OutputSection } from "./OutputSection";
import { SlidersIcon } from "./icons";

type SettingsTab = "output" | "about";

type SettingsPanelProps = {
  settings: SettingsResponse;
  onUpdateOutput: (patch: OutputSettingsPatch) => Promise<unknown>;
  onChooseFixedFolder: () => Promise<SettingsResponse | null>;
  onBack: () => void;
  onDismiss: () => void;
};

export function SettingsPanel({
  settings,
  onUpdateOutput,
  onChooseFixedFolder,
  onBack,
  onDismiss,
}: SettingsPanelProps) {
  const [tab, setTab] = useState<SettingsTab>("output");

  return (
    <div
      className="confirmation-overlay"
      onClick={(event) => {
        if (event.target === event.currentTarget) onDismiss();
      }}
    >
      <section
        className="confirmation-panel relative"
        aria-labelledby="settings-title"
      >
        <div
          className="flex h-4 cursor-grab items-center justify-center active:cursor-grabbing"
          data-tauri-drag-region
          title="Drag to move Quicklet"
        >
          <span className="pointer-events-none h-1 w-12 rounded-full bg-white/25" />
        </div>

        <header
          className="flex cursor-grab items-start gap-3 active:cursor-grabbing"
          data-tauri-drag-region
          title="Drag to move Quicklet"
        >
          <span className="confirmation-icon pointer-events-none">
            <SlidersIcon className="h-5 w-5" />
          </span>
          <div className="pointer-events-none min-w-0 flex-1">
            <h2 id="settings-title" className="text-sm font-semibold text-white">
              Settings
            </h2>
            <p className="mt-0.5 text-[11px] text-white/45">
              Output and product information
            </p>
          </div>
        </header>

        <div
          role="tablist"
          aria-label="Settings sections"
          className="grid grid-cols-2 gap-1.5 rounded-xl border border-white/10 bg-white/[0.03] p-1.5"
        >
          <button
            type="button"
            role="tab"
            aria-selected={tab === "output"}
            className={`rounded-lg px-2 py-1.5 text-xs font-medium transition-colors ${
              tab === "output"
                ? "bg-white/15 text-white"
                : "text-white/55 hover:bg-white/10 hover:text-white"
            }`}
            onClick={() => setTab("output")}
          >
            Output
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "about"}
            className={`rounded-lg px-2 py-1.5 text-xs font-medium transition-colors ${
              tab === "about"
                ? "bg-white/15 text-white"
                : "text-white/55 hover:bg-white/10 hover:text-white"
            }`}
            onClick={() => setTab("about")}
          >
            About
          </button>
        </div>

        <div role="tabpanel" className="min-h-0 flex-1 overflow-y-auto">
          {tab === "output" ? (
            <OutputSection
              settings={settings}
              onUpdate={onUpdateOutput}
              onChooseFixedFolder={onChooseFixedFolder}
            />
          ) : (
            <AboutSection />
          )}
        </div>

        <div className="confirmation-footer flex items-center justify-between text-[10px]">
          <button
            type="button"
            className="text-white/45 transition-colors hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/30"
            onClick={onBack}
          >
            &larr; Back
          </button>
          <button
            type="button"
            className="text-white/45 transition-colors hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/30"
            onClick={onDismiss}
          >
            Close
          </button>
        </div>
      </section>
    </div>
  );
}
