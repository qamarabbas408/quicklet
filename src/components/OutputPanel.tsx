import type { ReactNode } from "react";
import type {
  CompressionPreset,
  CompressionSourceInfo,
  ConversionResult,
  ImageBackground,
  ImageCompressionSourceInfo,
  ImageFormat,
  ImageResizeSourceInfo,
  ResizePlan,
  ImageSourceInfo,
  OperationProgress,
  OutputDirectoryInfo,
  OutputInfo,
  PageSelectionMode,
  PageSelectionPlan,
  RadialAction,
  RotateSourceInfo,
  SplitMode,
  SplitPlan,
} from "../lib/actions";
import { IMAGE_BACKGROUNDS } from "../lib/actions";
import type { InputSelection } from "../lib/input";
import { formatBytes, formatFileCount, formatPageRanges } from "../lib/format";
import type { ActionUiConfig, ResultKey } from "../lib/actionConfig";
import { actionConfig } from "../lib/actionConfig";
import { DEFAULT_SETTINGS, type OutputSettings } from "../lib/settings";

type OutputPanelProps = {
  actionId: string;
  config?: ActionUiConfig;
  outputSettings?: OutputSettings;
  fallbackReason?: string | null;
  category: RadialAction | null;
  actionLabel: string;
  selection: InputSelection;
  output: OutputInfo | null;
  outputDirectory: OutputDirectoryInfo | null;
  isChoosing: boolean;
  isConverting: boolean;
  imageSource: ImageSourceInfo | null;
  imageFormat: ImageFormat | null;
  imageQuality: number;
  imageBackground: ImageBackground;
  imageCompressionSource: ImageCompressionSourceInfo | null;
  imageCompressionQuality: number;
  imageResizeSource: ImageResizeSourceInfo | null;
  imageResizePlan: ResizePlan | null;
  compressionPreset: CompressionPreset;
  compressSource: CompressionSourceInfo | null;
  pageSelectionMode: PageSelectionMode | null;
  pagePlan: PageSelectionPlan | null;
  rotateSource: RotateSourceInfo | null;
  rotateTurns: Record<number, number>;
  splitMode: SplitMode;
  splitPlan: SplitPlan | null;
  progress: OperationProgress | null;
  result: ConversionResult | null;
  error: string | null;
  resultError: string | null;
  isCancellingOperation: boolean;
  onChooseOutput: (forceDialog?: boolean) => void;
  onConvert: () => void;
  onCancelOperation: () => void;
  onReveal: () => void;
  onOpen: () => void;
  onOpenFolder: () => void;
  onBack: () => void;
  onDismiss: () => void;
};

export function OutputPanel({
  actionId,
  config,
  outputSettings = DEFAULT_SETTINGS.output,
  fallbackReason = null,
  category,
  actionLabel,
  selection,
  output,
  outputDirectory,
  isChoosing,
  isConverting,
  imageSource,
  imageFormat,
  imageQuality,
  imageBackground,
  imageCompressionSource,
  imageCompressionQuality,
  imageResizeSource,
  imageResizePlan,
  compressionPreset,
  compressSource,
  pageSelectionMode,
  pagePlan,
  rotateSource,
  rotateTurns,
  splitMode,
  splitPlan,
  progress,
  result,
  error,
  resultError,
  isCancellingOperation,
  onChooseOutput,
  onConvert,
  onCancelOperation,
  onReveal,
  onOpen,
  onOpenFolder,
  onBack,
  onDismiss,
}: OutputPanelProps) {
  const CategoryIcon = category?.icon;
  const ui = config ?? actionConfig[actionId];
  const isNonAskOutput = outputSettings.saveLocation !== "ask";
  const outputDirectoryPath =
    ui.output === "directory"
      ? outputDirectory?.directory ?? null
      : output?.directory ?? null;
  const outputPathParts = outputDirectoryPath
    ? outputDirectoryPath.split(/[\\/]/).filter(Boolean)
    : [];
  const outputFolderName =
    outputPathParts.length > 0
      ? outputPathParts[outputPathParts.length - 1]
      : outputDirectoryPath;
  const revealLabel = /Mac/i.test(navigator.userAgent)
    ? "Reveal in Finder"
    : "Show in folder";
  const files = result?.files ?? [];
  const hasFileList = files.length > 0;
  const compression = result?.compression;
  const imageCompression = result?.imageCompression;
  const imageResize = result?.imageResize;
  const archive = result?.archive;
  const resizeModeLabel = (mode: string) =>
    mode === "fit" ? "Fit" : mode === "crop" ? "Crop" : mode === "stretch" ? "Stretch" : mode;
  const resizeFilterLabel = (filter: string) =>
    filter === "nearest"
      ? "Nearest"
      : filter === "triangle"
        ? "Triangle"
        : filter === "catmull-rom"
          ? "Catmull-Rom"
          : filter === "gaussian"
            ? "Gaussian"
            : filter === "lanczos3"
              ? "Lanczos3"
              : filter;
  const isPageSelection = pageSelectionMode !== null;
  const isExtract = pageSelectionMode === "extract";
  const rotatePages = Object.keys(rotateTurns)
    .map(Number)
    .sort((a, b) => a - b);
  const canConvert =
    ui.output === "directory"
      ? outputDirectory !== null &&
        splitPlan !== null &&
        !isChoosing &&
        !isConverting
      : ui.result === "rotate"
        ? output !== null &&
          rotatePages.length > 0 &&
          !isChoosing &&
          !isConverting
        : isPageSelection
          ? output !== null &&
            pagePlan !== null &&
            !isChoosing &&
            !isConverting
          : output !== null && !isChoosing && !isConverting;
  const splitExcluded = splitPlan?.excludedPages ?? [];
  const splitIncluded = splitPlan
    ? splitPlan.outputs.reduce((sum, item) => sum + item.pages.length, 0)
    : 0;
  const imageDestination =
    imageSource?.destinations.find((option) => option.id === imageFormat) ??
    null;
  const imageDimensions = imageSource
    ? imageSource.orientation >= 5
      ? `${imageSource.height}×${imageSource.width}`
      : `${imageSource.width}×${imageSource.height}`
    : null;
  const imageDimensionsSuffix = imageSource
    ? imageSource.orientation === 1
      ? " (unchanged)"
      : " after EXIF rotation"
    : "";
  const busyLabel = ui.labels.busy;
  const isOperationRunning = progress?.status === "running";
  const progressMessage = progress?.message ?? busyLabel;
  const progressCompleted =
    progress && typeof progress.completed === "number" ? progress.completed : null;
  const progressTotal =
    progress && typeof progress.total === "number" ? progress.total : null;
  const progressPercent =
    progress && progress.determinate && progressTotal && progressTotal > 0
      ? Math.min(
          100,
          Math.max(0, ((progressCompleted ?? 0) / progressTotal) * 100),
        )
      : null;
  const etaText =
    typeof progress?.etaSeconds === "number"
      ? (() => {
          const totalSeconds = Math.max(0, Math.round(progress.etaSeconds));
          if (totalSeconds < 45) {
            return `About ${totalSeconds} seconds remaining`;
          }
          if (totalSeconds < 90) {
            return "About 1 minute remaining";
          }
          if (totalSeconds < 3600) {
            const minutes = Math.max(1, Math.round(totalSeconds / 60));
            return `About ${minutes} minute${minutes === 1 ? "" : "s"} remaining`;
          }
          const hours = Math.max(1, Math.round(totalSeconds / 3600));
          return `About ${hours} hour${hours === 1 ? "" : "s"} remaining`;
        })()
      : progress && progress.determinate
        ? "Estimating time remaining…"
        : null;
  const actionLabelForButton = ui.labels.action;
  const retryLabel = ui.labels.retry;
  const presetLabel = (preset: CompressionPreset) =>
    preset === "light"
      ? "Light"
      : preset === "strong"
        ? "Strong"
        : "Balanced";

  const resultTitleByKey: Partial<Record<ResultKey, string>> = {
    archive: "ZIP created",
    imageConvert: "Image converted",
    pdfCompression: "Compression complete",
    rotate: "Pages rotated",
    pageSelection: isExtract ? "Pages extracted" : "Pages deleted",
    merge: "PDF created",
    convertToPdf: "PDF created",
    split: "PDFs created",
  };
  const resultTitle = !result
    ? "Output"
    : hasFileList
      ? files.length === 1
        ? "PDF created"
        : "PDFs created"
      : imageResize?.noOp
        ? "No resize needed"
        : imageCompression?.status === "no-reduction"
          ? "No reduction"
          : (ui.result && resultTitleByKey[ui.result]) || ui.labels.resultTitle;

  const resultImage = result?.image;
  const genericResultDetails = result ? (
    <p className="mt-2 text-[10px] text-white/45">
                    {result.pages} {result.pages === 1 ? "page" : "pages"} ·{" "}
                    {formatBytes(result.bytesWritten)}
                  </p>
  ) : null;
  const resultDetailsByKey: Partial<Record<ResultKey, ReactNode>> = {
    archive: archive ? (
      <>
                    <p className="mt-2 text-[10px] text-white/45">
                      {archive.entries}{" "}
                      {archive.entries === 1 ? "entry" : "entries"} ·{" "}
                      {formatBytes(archive.outputBytes)}
                    </p>
                    <p className="mt-1 text-[10px] text-white/45">
                      Input {formatBytes(archive.inputBytes)} · Skipped{" "}
                      {archive.skipped}{" "}
                      {archive.skipped === 1 ? "item" : "items"}
                    </p>
                    <p className="mt-1 text-[10px] text-white/40">
                      Junk files, system metadata, and symlinks are excluded.
                    </p>
                  </>
    ) : genericResultDetails,
    imageResize: imageResize ? (
      <>
                    <p className="mt-2 text-[10px] text-white/45">
                      {imageResize.sourceWidth}×{imageResize.sourceHeight} →{" "}
                      {imageResize.outputWidth}×{imageResize.outputHeight} ·{" "}
                      {imageResize.formatLabel} ·{" "}
                      {formatBytes(imageResize.outputBytes)}
                    </p>
                    <p className="mt-1 text-[10px] text-white/45">
                      {imageResize.mode} · {imageResize.filter}
                      {imageResize.orientationApplied
                        ? " · EXIF orientation applied"
                        : ""}
                    </p>
                    {imageResize.noOp ? (
                      <p className="mt-1 text-[10px] text-emerald-200/85">
                        No resize needed — the exact original bytes were copied.
                      </p>
                    ) : (
                      <p className="mt-1 text-[10px] text-white/40">
                        ICC/EXIF preserved where present. Orientation metadata
                        normalized. Unsupported ancillary metadata removed.
                      </p>
                    )}
                  </>
    ) : genericResultDetails,
    imageCompression: imageCompression ? (
      <>
                    <p className="mt-2 text-[10px] text-white/45">
                      {imageCompression.width}×{imageCompression.height} ·{" "}
                      {imageCompression.formatLabel} ·{" "}
                      {formatBytes(imageCompression.outputBytes)}
                    </p>
                    <p className="mt-1 text-[10px] text-white/45">
                      Original {formatBytes(imageCompression.originalBytes)} ·{" "}
                      Saved {formatBytes(imageCompression.savedBytes)} (
                      {imageCompression.reductionPercent.toFixed(1)}%)
                    </p>
                    {imageCompression.status === "no-reduction" ? (
                      <p className="mt-1 text-[10px] text-amber-200/85">
                        No reduction — the exact original bytes were copied.
                        All original metadata is retained.
                      </p>
                    ) : (
                      <p className="mt-1 text-[10px] text-white/40">
                        ICC/EXIF preserved where present. XMP/IPTC and
                        unsupported ancillary metadata were removed.
                      </p>
                    )}
                  </>
    ) : genericResultDetails,
    imageConvert: resultImage ? (
      <>
                    <p className="mt-2 text-[10px] text-white/45">
                      {resultImage.width}×{resultImage.height} ·{" "}
                      {resultImage.formatLabel} ·{" "}
                      {formatBytes(result.bytesWritten)}
                    </p>
                    {resultImage.flattened && (
                      <p className="mt-1 text-[10px] text-amber-200/85">
                        Transparent areas were filled with{" "}
                        {IMAGE_BACKGROUNDS[imageBackground].label.toLowerCase()}.
                      </p>
                    )}
                  </>
    ) : genericResultDetails,
  };
  const resultDetails =
    (ui.result && resultDetailsByKey[ui.result]) || genericResultDetails;

  const summaryByResult: Partial<Record<ResultKey, ReactNode>> = {
    archive: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Items</span>
                  <span className="text-white/85">
                    {formatFileCount(selection.files.length)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">ZIP</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Junk handling</span>
                  <span className="text-white/85">Exclude and count</span>
                </div>
                <p className="mt-1 text-[10px] text-white/40">
                  Folders keep their relative structure. Symlinks and junk files
                  are skipped. Empty folders are preserved.
                </p>
              </div>
    ),
    imageResize: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Source</span>
                  <span className="text-white/85">
                    {imageResizeSource
                      ? `${imageResizeSource.effectiveWidth}×${imageResizeSource.effectiveHeight} displayed`
                      : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Output</span>
                  <span className="text-white/85">
                    {imageResizePlan
                      ? `${imageResizePlan.outputWidth}×${imageResizePlan.outputHeight}`
                      : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Mode / filter</span>
                  <span className="text-white/85">
                    {imageResizePlan
                      ? `${resizeModeLabel(imageResizePlan.mode)} · ${resizeFilterLabel(imageResizePlan.filter)}`
                      : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">JPEG quality</span>
                  <span className="text-white/85">
                    {imageResizeSource?.format === "jpeg"
                      ? imageResizeSource.jpegQuality
                      : "Lossless output"}
                  </span>
                </div>
                {imageResizePlan && !imageResizePlan.requiresResampling && (
                  <p className="mt-1 text-[10px] text-emerald-200/80">
                    {imageResizeSource?.orientation === 1
                      ? "No geometry change: original bytes will be copied."
                      : "No scaling needed; orientation will be applied."}
                  </p>
                )}
                <p className="mt-1 text-[10px] text-white/40">
                  Crop removes content. Stretch may distort. JPEG is re-encoded
                  at quality 90. Unsupported ancillary metadata is removed.
                </p>
              </div>
    ),
    imageCompression: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">
                    {imageCompressionSource?.formatLabel ?? "—"} (unchanged)
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Dimensions</span>
                  <span className="text-white/85">
                    {imageCompressionSource
                      ? `${imageCompressionSource.width}×${imageCompressionSource.height} (unchanged)`
                      : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Method</span>
                  <span className="text-white/85">
                    {imageCompressionSource?.format === "jpeg"
                      ? `JPEG quality ${imageCompressionQuality}`
                      : imageCompressionSource?.format === "png"
                        ? "PNG lossless"
                        : "WebP lossless"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Transparency</span>
                  <span className="text-white/85">
                    {imageCompressionSource?.hasAlpha ? "Preserved" : "None"}
                  </span>
                </div>
                <div className="mt-1 flex items-start justify-between gap-3 text-[11px]">
                  <span className="shrink-0 text-white/45">Metadata</span>
                  <span className="text-right text-white/70">
                    ICC/EXIF preserved; XMP/IPTC and ancillary metadata removed
                    if the file is reduced.
                  </span>
                </div>
              </div>
    ),
    imageConvert: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">
                    {imageDestination?.label ?? "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Source</span>
                  <span className="text-white/85">
                    {imageSource?.formatLabel ?? "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Dimensions</span>
                  <span className="text-white/85">
                    {imageDimensions
                      ? `${imageDimensions}${imageDimensionsSuffix}`
                      : "—"}
                  </span>
                </div>
                {imageDestination?.lossy && (
                  <div className="mt-1 flex items-center justify-between text-[11px]">
                    <span className="text-white/45">Quality</span>
                    <span className="text-white/85">{imageQuality}</span>
                  </div>
                )}
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Transparency</span>
                  <span className="text-white/85">
                    {!imageSource?.hasAlpha
                      ? "None"
                      : imageDestination?.supportsAlpha === false
                        ? `Filled with ${IMAGE_BACKGROUNDS[imageBackground].label.toLowerCase()}`
                        : "Preserved"}
                  </span>
                </div>
              </div>
    ),
    rotate: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Pages</span>
                  <span className="text-white/85">
                    {rotateSource?.pages ?? "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Rotated pages</span>
                  <span className="text-white/85">{rotatePages.length}</span>
                </div>
                <div className="mt-1 flex items-start justify-between gap-3 text-[11px]">
                  <span className="shrink-0 text-white/45">Rotations</span>
                  <span className="text-right text-white/85">
                    {rotatePages.length > 0
                      ? `Pages ${formatPageRanges(rotatePages)}`
                      : "None"}
                  </span>
                </div>
                {rotateSource?.hasSignature && (
                  <p className="mt-2 text-[10px] text-amber-200/85">
                    Saving will invalidate the existing digital signature.
                  </p>
                )}
              </div>
    ),
    pageSelection: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Mode</span>
                  <span className="text-white/85">
                    {isExtract ? "Extract pages" : "Delete pages"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    {isExtract ? "Selected pages" : "Remove pages"}
                  </span>
                  <span className="text-white/85">
                    {pagePlan?.selectedPages.length ?? "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    {isExtract ? "Output pages" : "Remaining pages"}
                  </span>
                  <span className="text-white/85">
                    {pagePlan?.outputCount ?? "—"}
                  </span>
                </div>
              </div>
    ),
    pdfCompression: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Pages</span>
                  <span className="text-white/85">
                    {compressSource?.pages ?? "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Preset</span>
                  <span className="text-white/85">
                    {presetLabel(compressionPreset)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Original size</span>
                  <span className="text-white/85">
                    {compressSource ? formatBytes(compressSource.bytes) : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Images detected</span>
                  <span className="text-white/85">
                    {compressSource?.images ?? "—"}
                  </span>
                </div>
              </div>
    ),
    split: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Mode</span>
                  <span className="text-white/85">
                    {splitMode === "every" ? "Every page" : "Custom ranges"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Output files</span>
                  <span className="text-white/85">
                    {splitPlan ? formatFileCount(splitPlan.outputs.length) : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Included pages</span>
                  <span className="text-white/85">
                    {splitPlan
                      ? `${splitIncluded} of ${splitPlan.pageCount}`
                      : "—"}
                  </span>
                </div>
                <div className="mt-1 flex items-start justify-between gap-3 text-[11px]">
                  <span className="shrink-0 text-white/45">Excluded</span>
                  <span
                    className={`text-right ${
                      splitExcluded.length > 0
                        ? "text-amber-200/85"
                        : "text-emerald-300/80"
                    }`}
                  >
                    {splitPlan
                      ? splitExcluded.length > 0
                        ? `Pages ${formatPageRanges(splitExcluded)}`
                        : "All pages included"
                      : "—"}
                  </span>
                </div>
              </div>
    ),
    merge: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    PDFs
                  </span>
                  <span className="text-white/85">
                    {formatFileCount(selection.files.length)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    Order
                  </span>
                  <span className="text-white/85">
                    Preserved
                  </span>
                </div>
              </div>
    ),
    convertToPdf: (
      <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Format</span>
                  <span className="text-white/85">PDF</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    Images
                  </span>
                  <span className="text-white/85">
                    {formatFileCount(selection.files.length)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">
                    Layout
                  </span>
                  <span className="text-white/85">
                    A4 portrait · fit with margins
                  </span>
                </div>
              </div>
    ),
  };
  const summaryBlock =
    (ui.result && summaryByResult[ui.result]) || summaryByResult.convertToPdf;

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
        aria-labelledby="output-title"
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
            <h2
              id="output-title"
              className="truncate text-sm font-semibold text-white"
            >
              {resultTitle}
            </h2>
            <p className="mt-0.5 text-[11px] text-white/45">{actionLabel}</p>
          </div>
        </header>

        {result ? (
          <>
            {hasFileList ? (
              <div className="rounded-xl border border-emerald-300/15 bg-emerald-300/[0.06] px-3 py-3">
                <p className="text-xs font-medium text-emerald-200/90">
                  {formatFileCount(files.length)}
                </p>
                <p className="mt-1 truncate text-[10px] text-white/40">
                  {result.directory}
                </p>
                <p className="mt-2 text-[10px] text-white/45">
                  {result.pages} {result.pages === 1 ? "page" : "pages"} ·{" "}
                  {formatBytes(result.bytesWritten)}
                </p>
                <ul
                  className="confirmation-list mt-2 max-h-28"
                  aria-label="Created PDF files"
                >
                  {files.map((file) => (
                    <li
                      key={file.name}
                      className="flex items-center justify-between gap-2 rounded-lg px-1.5 py-1 text-[10px]"
                    >
                      <span
                        className="min-w-0 truncate text-white/75"
                        title={file.name}
                      >
                        {file.name}
                      </span>
                      <span className="shrink-0 text-white/35">
                        {file.pages}p · {formatBytes(file.bytesWritten)}
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            ) : (
              <div className="rounded-xl border border-emerald-300/15 bg-emerald-300/[0.06] px-3 py-3">
                <p className="text-xs font-medium text-emerald-200/90">
                  {result.name}
                </p>
                <p className="mt-1 truncate text-[10px] text-white/40">
                  {result.directory}
                </p>
                {resultDetails}
              </div>
            )}

            {compression && (
              <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Original</span>
                  <span className="text-white/85">
                    {formatBytes(compression.originalBytes)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Output</span>
                  <span className="text-white/85">
                    {formatBytes(compression.outputBytes)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Saved</span>
                  <span className="text-white/85">
                    {formatBytes(compression.savedBytes)}
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Reduction</span>
                  <span
                    className={
                      compression.reductionPercent > 0
                        ? "text-emerald-200/90"
                        : "text-amber-200/85"
                    }
                  >
                    {compression.reductionPercent.toFixed(1)}%
                  </span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Preset</span>
                  <span className="text-white/85">{compression.preset}</span>
                </div>
                <div className="mt-1 flex items-center justify-between text-[11px]">
                  <span className="text-white/45">Images recompressed</span>
                  <span className="text-white/85">
                    {compression.imagesRecompressed}
                  </span>
                </div>
                <div className="mt-1 flex items-start justify-between gap-3 text-[11px]">
                  <span className="shrink-0 text-white/45">Status</span>
                  <span
                    className={`text-right ${
                      compression.status === "reduced"
                        ? "text-emerald-200/90"
                        : "text-amber-200/85"
                    }`}
                  >
                    {compression.status === "reduced"
                      ? "Reduced"
                      : "No reduction — original retained"}
                  </span>
                </div>
                {compression.status === "no-reduction" && (
                  <p className="mt-2 text-[10px] text-white/35">
                    The compressed candidate was not smaller, so the exact
                    original bytes were written to the destination.
                  </p>
                )}
              </div>
            )}

            {resultError && (
              <p
                role="alert"
                className="max-h-20 shrink-0 overflow-y-auto text-[11px] break-words text-red-300/90 [overflow-wrap:anywhere]"
              >
                {resultError}
              </p>
            )}

            <button
              type="button"
              className="w-full rounded-lg border border-white/15 bg-white/10 px-3 py-2 text-xs font-medium text-white transition-colors hover:bg-white/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40"
              onClick={onReveal}
            >
              {revealLabel}
            </button>
            <button
              type="button"
              className="w-full rounded-lg border border-white/10 bg-white/[0.04] px-3 py-2 text-xs text-white/70 transition-colors hover:bg-white/10 hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40"
              onClick={hasFileList ? onOpenFolder : onOpen}
            >
              {hasFileList
                ? "Open folder"
                : archive
                  ? "Open ZIP"
                  : result.image || result.imageCompression || result.imageResize
                    ? "Open image"
                    : "Open PDF"}
            </button>
          </>
        ) : (
          <>
            {summaryBlock}

            <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
              <p className="text-[10px] uppercase tracking-wide text-white/35">
                Save to
              </p>
              {ui.output === "directory" ? (
                outputDirectory ? (
                  <p className="mt-1 truncate text-[10px] text-white/60">
                    {outputDirectory.directory}
                  </p>
                ) : (
                  <p className="mt-1 text-xs text-white/45">
                    No folder selected
                  </p>
                )
              ) : output ? (
                <>
                  <p className="mt-1 truncate text-xs font-medium text-white/85">
                    {output.name}
                  </p>
                  <p className="mt-0.5 truncate text-[10px] text-white/35">
                    {output.directory}
                  </p>
                </>
              ) : (
                <p className="mt-1 text-xs text-white/45">
                  No destination selected
                </p>
              )}
            </div>

            {error && (
              <p
                role="alert"
                className="max-h-20 shrink-0 overflow-y-auto text-[11px] break-words text-red-300/90 [overflow-wrap:anywhere]"
              >
                {error}
              </p>
            )}

            {progress?.status === "cancelled" && !isConverting && (
              <p className="text-[11px] text-white/45">{progress.message}</p>
            )}

            {(isConverting || isOperationRunning) && (
              <div className="rounded-xl border border-white/10 bg-white/[0.03] px-3 py-2.5">
                <div className="mb-2 flex items-center justify-between gap-3 text-[11px]">
                  <span className="flex items-center gap-2 text-white/70">
                    <span className="conversion-spinner" />
                    {progressMessage || busyLabel}
                  </span>
                  {progressPercent !== null ? (
                    <span className="text-white/45">
                      {Math.round(progressPercent)}%
                    </span>
                  ) : null}
                  {isOperationRunning && !result ? (
                    <button
                      type="button"
                      className="rounded-md border border-white/15 bg-white/5 px-2 py-1 text-[10px] font-medium text-white/75 transition-colors hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-50"
                      disabled={isCancellingOperation || isChoosing}
                      onClick={onCancelOperation}
                    >
                      {isCancellingOperation ? "Cancelling…" : "Cancel"}
                    </button>
                  ) : null}
                </div>
                {progressPercent !== null ? (
                  <div className="h-2 overflow-hidden rounded-full bg-white/10">
                    <div
                      className="h-full rounded-full bg-emerald-400 transition-[width] duration-200"
                      style={{ width: `${progressPercent}%` }}
                    />
                  </div>
                ) : (
                  <div className="h-2 overflow-hidden rounded-full bg-white/10">
                    <div className="h-full w-1/3 animate-pulse rounded-full bg-white/50" />
                  </div>
                )}
                {progress && progress.determinate && progressCompleted !== null && progressTotal !== null && (
                  <p className="mt-2 text-[10px] text-white/45">
                    {progress.unit === "bytes"
                      ? `${formatBytes(progressCompleted)} / ${formatBytes(progressTotal)}`
                      : `${progressCompleted} / ${progressTotal} ${progress.unit ?? "items"}`}
                  </p>
                )}
                {etaText && (
                  <p className="mt-2 text-[10px] text-emerald-200/80">{etaText}</p>
                )}
              </div>
            )}

            {!isNonAskOutput && (
              <button
                type="button"
                className="w-full rounded-lg border border-white/15 bg-white/10 px-3 py-2 text-xs font-medium text-white transition-colors hover:bg-white/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-50"
                disabled={isChoosing || isConverting}
                onClick={() => onChooseOutput()}
              >
                {isChoosing
                  ? ui.output === "directory"
                    ? "Choosing folder…"
                    : "Choosing destination…"
                  : ui.output === "directory"
                    ? outputDirectory
                      ? "Change output folder"
                      : "Choose output folder"
                    : output
                      ? "Change destination"
                      : "Choose destination"}
              </button>
            )}

            <button
              type="button"
              className="w-full rounded-lg border border-white/15 bg-white/10 px-3 py-2 text-xs font-medium text-white transition-colors hover:bg-white/15 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/40 disabled:cursor-not-allowed disabled:opacity-40"
              disabled={!canConvert}
              onClick={onConvert}
            >
              {isConverting
                ? busyLabel
                : error
                  ? retryLabel
                  : isNonAskOutput
                    ? "Save"
                    : actionLabelForButton}
            </button>
            {isNonAskOutput && (
              <div className="space-y-1 text-center">
                <p className="text-[10px] text-white/45">
                  {outputFolderName
                    ? `Saving to ${outputFolderName}`
                    : "Saving to the selected folder"}
                  {" · "}
                  <button
                    type="button"
                    className="text-emerald-200/85 underline decoration-emerald-200/30 underline-offset-2 hover:text-emerald-100"
                    onClick={() => onChooseOutput(true)}
                  >
                    Choose location…
                  </button>
                </p>
                {fallbackReason && (
                  <p role="status" className="text-[10px] text-amber-200/85">
                    {fallbackReason}
                  </p>
                )}
              </div>
            )}
          </>
        )}

        <div className="confirmation-footer flex items-center justify-between text-[10px]">
          <button
            type="button"
            className="text-white/45 transition-colors hover:text-white focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-white/30 disabled:opacity-40"
            disabled={isConverting}
            onClick={onBack}
          >
            &larr; {ui.labels.back}
          </button>
          <span className="text-white/30">Esc to dismiss</span>
        </div>
      </section>
    </div>
  );
}
