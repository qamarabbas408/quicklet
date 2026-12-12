import type { ComponentType } from "react";
import type {
  CropAlignment,
  ImageResizeSourceInfo,
  ResizeFilter,
  ResizeMode,
  ResizePlan,
  ResizePreset,
} from "../lib/actions";
import { formatBytes } from "../lib/format";

type ImageResizeSettingsProps = {
  source: ImageResizeSourceInfo;
  mode: ResizeMode;
  filter: ResizeFilter;
  width: string;
  height: string;
  keepAspect: boolean;
  cropAlignment: CropAlignment;
  preset: ResizePreset;
  plan: ResizePlan | null;
  planError: string | null;
  isPlanning: boolean;
  categoryIcon?: ComponentType<{ className?: string }>;
  onModeChange: (mode: ResizeMode) => void;
  onFilterChange: (filter: ResizeFilter) => void;
  onWidthChange: (value: string) => void;
  onHeightChange: (value: string) => void;
  onKeepAspectChange: (value: boolean) => void;
  onPresetChange: (preset: ResizePreset) => void;
  onCropAlignmentChange: (alignment: CropAlignment) => void;
  onBack: () => void;
  onContinue: () => void;
  onDismiss: () => void;
};

const modes: Array<{ id: ResizeMode; label: string; description: string }> = [
  { id: "fit", label: "Fit", description: "Contain within the target box" },
  { id: "crop", label: "Crop", description: "Fill the target and remove excess" },
  { id: "stretch", label: "Stretch", description: "Force exact dimensions" },
];

const filters: Array<{ id: ResizeFilter; label: string }> = [
  { id: "nearest", label: "Nearest" },
  { id: "triangle", label: "Triangle" },
  { id: "catmull-rom", label: "Catmull-Rom" },
  { id: "gaussian", label: "Gaussian" },
  { id: "lanczos3", label: "Lanczos3" },
];

const alignments: Array<{ id: CropAlignment; label: string; symbol: string }> = [
  { id: "top-left", label: "Top left", symbol: "↖" },
  { id: "top", label: "Top", symbol: "↑" },
  { id: "top-right", label: "Top right", symbol: "↗" },
  { id: "left", label: "Left", symbol: "←" },
  { id: "center", label: "Center", symbol: "•" },
  { id: "right", label: "Right", symbol: "→" },
  { id: "bottom-left", label: "Bottom left", symbol: "↙" },
  { id: "bottom", label: "Bottom", symbol: "↓" },
  { id: "bottom-right", label: "Bottom right", symbol: "↘" },
];

const presets: Array<{ id: ResizePreset; label: string }> = [
  { id: "25", label: "25%" },
  { id: "50", label: "50%" },
  { id: "75", label: "75%" },
  { id: "custom", label: "Custom" },
];

export function ImageResizeSettings({
  source,
  mode,
  filter,
  width,
  height,
  keepAspect,
  cropAlignment,
  preset,
  plan,
  planError,
  isPlanning,
  categoryIcon,
  onModeChange,
  onFilterChange,
  onWidthChange,
  onHeightChange,
  onKeepAspectChange,
  onPresetChange,
  onCropAlignmentChange,
  onBack,
  onContinue,
  onDismiss,
}: ImageResizeSettingsProps) {
  const CategoryIcon = categoryIcon;
  const isStretch = mode === "stretch";
  const isCrop = mode === "crop";
  const sourceDimensions =
    source.width === source.effectiveWidth &&
    source.height === source.effectiveHeight
      ? `${source.effectiveWidth}×${source.effectiveHeight}`
      : `${source.effectiveWidth}×${source.effectiveHeight} displayed (${source.width}×${source.height} stored)`;
  const canContinue = plan !== null && planError === null && !isPlanning;

  return (
    <div
      className="confirmation-overlay"
      onClick={(event) => {
        if (event.target === event.currentTarget) {
          onDismiss();
        }
      }}
    >
      <section
        className="confirmation-panel relative"
        aria-labelledby="image-resize-settings-title"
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
            {CategoryIcon ? <CategoryIcon className="h-5 w-5" /> : null}
          </span>
          <div className="pointer-events-none min-w-0 flex-1">
            <div className="flex items-baseline justify-between gap-2">
              <h2
                id="image-resize-settings-title"
                className="truncate text-sm font-semibold text-white"
              >
                Resize settings
              </h2>
              <span className="shrink-0 text-[11px] text-white/40">
                Resize Image
              </span>
            </div>
            <p className="mt-0.5 truncate text-[11px] text-white/45">
              {source.name} · {source.formatLabel} · {sourceDimensions} ·{" "}
              {formatBytes(source.bytes)}
            </p>
          </div>
        </header>

        <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
          <p className="text-[10px] uppercase tracking-wide text-white/35">
            Mode
          </p>
          <div className="mt-1.5 grid grid-cols-3 gap-1.5">
            {modes.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-pressed={mode === item.id}
                className={`rounded-lg border px-2 py-1.5 text-xs transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 ${
                  mode === item.id
                    ? "border-white/25 bg-white/15 text-white"
                    : "border-white/10 bg-white/[0.03] text-white/60 hover:bg-white/10 hover:text-white"
                }`}
                onClick={() => onModeChange(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>
          <p className="mt-1.5 text-[10px] text-white/35">
            {modes.find((item) => item.id === mode)?.description}
          </p>
          {isCrop && (
            <p className="mt-1 text-[10px] text-amber-100/80">
              Crop fills the target size by removing image content outside the
              selected area.
            </p>
          )}
          {isStretch && (
            <p role="alert" className="mt-1 text-[10px] text-amber-100/90">
              Stretch forces exact dimensions and may distort proportions.
              Aspect lock is disabled.
            </p>
          )}
        </div>

        <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
          <p className="text-[10px] uppercase tracking-wide text-white/35">
            Size
          </p>
          <div className="mt-1.5 flex gap-1.5">
            {presets.map((item) => (
              <button
                key={item.id}
                type="button"
                aria-pressed={preset === item.id}
                className={`flex-1 rounded-lg border px-1.5 py-1 text-[10px] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 ${
                  preset === item.id
                    ? "border-white/25 bg-white/15 text-white"
                    : "border-white/10 bg-white/[0.03] text-white/60 hover:bg-white/10 hover:text-white"
                }`}
                onClick={() => onPresetChange(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>

          <div className="mt-2 flex items-end gap-2">
            <label className="flex-1 text-[10px] text-white/45">
              Width
              <input
                type="number"
                min={1}
                inputMode="numeric"
                value={width}
                onChange={(event) => onWidthChange(event.currentTarget.value)}
                className="mt-1 w-full rounded-md border border-white/10 bg-black/30 px-2 py-1.5 text-xs text-white outline-none focus:border-white/30"
                aria-label="Width"
              />
            </label>
            <button
              type="button"
              aria-pressed={keepAspect}
              aria-label="Lock aspect ratio"
              disabled={isStretch}
              className={`mb-0.5 rounded-md border px-2 py-1.5 text-[10px] transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-40 ${
                keepAspect
                  ? "border-emerald-300/30 bg-emerald-300/10 text-emerald-100"
                  : "border-white/10 bg-white/[0.03] text-white/45"
              }`}
              onClick={() => onKeepAspectChange(!keepAspect)}
            >
              {keepAspect ? "Locked" : "Unlocked"}
            </button>
            <label className="flex-1 text-[10px] text-white/45">
              Height
              <input
                type="number"
                min={1}
                inputMode="numeric"
                value={height}
                onChange={(event) => onHeightChange(event.currentTarget.value)}
                className="mt-1 w-full rounded-md border border-white/10 bg-black/30 px-2 py-1.5 text-xs text-white outline-none focus:border-white/30"
                aria-label="Height"
              />
            </label>
          </div>
          <p className="mt-1 text-[10px] text-white/30">
            One blank field is derived from the effective source aspect ratio.
          </p>
        </div>

        {isCrop && (
          <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
            <p className="text-[10px] uppercase tracking-wide text-white/35">
              Crop alignment
            </p>
            <div
              className="mx-auto mt-2 grid w-[108px] grid-cols-3 gap-1"
              role="group"
              aria-label="Crop alignment"
            >
              {alignments.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  aria-label={item.label}
                  aria-pressed={cropAlignment === item.id}
                  className={`flex h-8 items-center justify-center rounded-md border text-sm transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 ${
                    cropAlignment === item.id
                      ? "border-white/25 bg-white/15 text-white"
                      : "border-white/10 bg-white/[0.03] text-white/35 hover:bg-white/10 hover:text-white/70"
                  }`}
                  onClick={() => onCropAlignmentChange(item.id)}
                >
                  {item.symbol}
                </button>
              ))}
            </div>
          </div>
        )}

        <label className="flex items-center justify-between rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5 text-[11px] text-white/50">
          Resampling
          <select
            className="rounded-md border border-white/10 bg-black/30 px-2 py-1 text-xs text-white outline-none focus:border-white/30"
            value={filter}
            aria-label="Resampling filter"
            onChange={(event) =>
              onFilterChange(event.currentTarget.value as ResizeFilter)
            }
          >
            {filters.map((item) => (
              <option key={item.id} value={item.id}>
                {item.label}
              </option>
            ))}
          </select>
        </label>

        <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
          <div className="flex items-center justify-between text-[11px]">
            <span className="text-white/45">Output preview</span>
            <span className="text-white/85">
              {isPlanning
                ? "Calculating…"
                : plan
                  ? `${plan.outputWidth}×${plan.outputHeight}`
                  : "—"}
            </span>
          </div>
          {plan && (
            <>
              <div className="mt-1 flex items-center justify-between text-[11px]">
                <span className="text-white/45">Mode / filter</span>
                <span className="text-white/85">
                  {modes.find((item) => item.id === plan.mode)?.label ??
                    plan.mode}{" "}
                  ·{" "}
                  {filters.find((item) => item.id === plan.filter)?.label ??
                    plan.filter}
                </span>
              </div>
              <div className="mt-1 flex items-center justify-between text-[11px]">
                <span className="text-white/45">Working memory</span>
                <span className="text-white/85">
                  ~{formatBytes(plan.estimatedWorkingBytes)}
                </span>
              </div>
              {isCrop && plan.crop && (
                <div className="mt-1 flex items-start justify-between gap-3 text-[11px]">
                  <span className="shrink-0 text-white/45">Crop</span>
                  <span className="text-right text-white/70">
                    {plan.crop.width}×{plan.crop.height} from{" "}
                    {plan.resizedWidth}×{plan.resizedHeight}
                  </span>
                </div>
              )}
              {!plan.requiresResampling && (
                <p className="mt-1 text-[10px] text-white/40">
                  {source.orientation === 1
                    ? "No geometry change: the exact original bytes will be copied."
                    : "No scaling is needed, but EXIF orientation will be applied."}
                </p>
              )}
            </>
          )}
          {planError && (
            <p role="alert" className="mt-1 text-[10px] text-red-300/90">
              {planError}
            </p>
          )}
        </div>

        <p className="rounded-lg border border-white/10 bg-white/[0.03] px-3 py-2 text-[10px] leading-relaxed text-white/45">
          JPEG resizing re-encodes at quality 90. ICC and EXIF are preserved;
          EXIF orientation is applied once and normalized. XMP, IPTC, PNG text,
          gamma, chromaticity, and other unsupported ancillary metadata are
          removed. Embedded EXIF thumbnails and dimension tags may become stale.
        </p>

        <button
          type="button"
          className="w-full rounded-lg border border-white/15 bg-white/10 px-3 py-2 text-xs font-medium text-white transition-colors hover:bg-white/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-40"
          disabled={!canContinue}
          onClick={onContinue}
        >
          Choose output
        </button>

        <div className="confirmation-footer flex items-center justify-between text-[10px]">
          <button
            type="button"
            className="text-white/45 transition-colors hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/30"
            onClick={onBack}
          >
            &larr; Files
          </button>
          <span className="text-white/30">Esc to dismiss</span>
        </div>
      </section>
    </div>
  );
}
