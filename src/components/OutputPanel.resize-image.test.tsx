import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OutputPanel } from "./OutputPanel";
import type {
  ConversionResult,
  ImageResizeSourceInfo,
  OperationProgress,
  ResizePlan,
} from "../lib/actions";

const source: ImageResizeSourceInfo = {
  name: "photo.jpg",
  format: "jpeg",
  formatLabel: "JPEG",
  width: 4000,
  height: 3000,
  effectiveWidth: 3000,
  effectiveHeight: 4000,
  bytes: 3_500_000,
  hasAlpha: false,
  orientation: 6,
  metadata: {
    hasIcc: true,
    hasExif: true,
    hasXmp: false,
    hasIptc: false,
    preservedBytes: 12_000,
  },
  maxInputBytes: 100 * 1024 * 1024,
  maxDimension: 16_384,
  maxPixels: 50_000_000,
  workingSetLimit: 1024 * 1024 * 1024,
  jpegQuality: 90,
};

const plan: ResizePlan = {
  mode: "fit",
  filter: "lanczos3",
  sourceWidth: 3000,
  sourceHeight: 4000,
  targetWidth: 1500,
  targetHeight: 2000,
  resizedWidth: 1500,
  resizedHeight: 2000,
  outputWidth: 1500,
  outputHeight: 2000,
  crop: null,
  requiresResampling: true,
  estimatedWorkingBytes: 80 * 1024 * 1024,
};

function renderPanel(
  overrides: Partial<React.ComponentProps<typeof OutputPanel>> = {},
) {
  const props = {
    category: null,
    actionLabel: "Resize Image",
    selection: {
      actionId: "images.resize",
      files: [
        {
          id: 1,
          name: "photo.jpg",
          extension: "jpg",
          kind: "JPEG image",
          size: 3_500_000,
          isDirectory: false,
        },
      ],
      limit: 1,
      duplicates: 0,
      limitSkipped: 0,
      rejected: 0,
      acceptsFolders: false,
    },
    output: { name: "Quicklet-Resize-photo.jpg", directory: "/Users/me/Pictures" },
    outputDirectory: null,
    isChoosing: false,
    isConverting: false,
    isMerge: false,
    isSplit: false,
    isCompress: false,
    isImageConvert: false,
    isImageCompress: false,
    isImageResize: true,
    isArchiveCreate: false,
    imageSource: null,
    imageFormat: null,
    imageQuality: 85,
    imageBackground: "white" as const,
    imageCompressionSource: null,
    imageCompressionQuality: 85,
    imageResizeSource: source,
    imageResizePlan: plan,
    compressionPreset: "balanced" as const,
    compressSource: null,
    pageSelectionMode: null,
    pagePlan: null,
    isRotate: false,
    rotateSource: null,
    rotateTurns: {},
    splitMode: "every" as const,
    splitPlan: null,
    progress: null,
    result: null,
    error: null,
    resultError: null,
    isCancellingOperation: false,
    onChooseOutput: vi.fn(),
    onConvert: vi.fn(),
    onCancelOperation: vi.fn(),
    onReveal: vi.fn(),
    onOpen: vi.fn(),
    onOpenFolder: vi.fn(),
    onBack: vi.fn(),
    onDismiss: vi.fn(),
    ...overrides,
  };
  render(<OutputPanel {...props} />);
  return props;
}

const running: OperationProgress = {
  operationId: "images.resize:1",
  status: "running",
  stage: "resizing",
  message: "Resizing image…",
  determinate: false,
};

describe("OutputPanel for image resizing", () => {
  it("shows effective source dimensions, output preview and disclosures", () => {
    const props = renderPanel();

    expect(screen.getByText("3000×4000 displayed")).toBeInTheDocument();
    expect(screen.getByText("1500×2000")).toBeInTheDocument();
    expect(screen.getByText("Fit · Lanczos3")).toBeInTheDocument();
    expect(screen.getByText("90")).toBeInTheDocument();
    expect(screen.getByText(/Crop removes content/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Resize Image" }));
    expect(props.onConvert).toHaveBeenCalledTimes(1);
  });

  it("shows stage-based progress without percentage or ETA and cancels", () => {
    const props = renderPanel({ isConverting: true, progress: running });

    expect(screen.getAllByText("Resizing image…").length).toBeGreaterThan(0);
    expect(screen.queryByText(/%/)).toBeNull();
    expect(screen.queryByText(/remaining/)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(props.onCancelOperation).toHaveBeenCalledTimes(1);
  });

  it("shows a retry state after an error", () => {
    renderPanel({ error: "Requested dimensions exceed the memory limit." });

    expect(screen.getByRole("alert")).toHaveTextContent(
      "Requested dimensions exceed the memory limit.",
    );
    expect(screen.getByRole("button", { name: "Retry resize" })).toBeInTheDocument();
  });

  it("reports a resized result and supports open, reveal and back", () => {
    const result: ConversionResult = {
      pages: 1,
      bytesWritten: 420_000,
      name: "Quicklet-Resize-photo.jpg",
      directory: "/Users/me/Pictures",
      imageResize: {
        format: "jpeg",
        formatLabel: "JPEG",
        sourceWidth: 3000,
        sourceHeight: 4000,
        outputWidth: 1500,
        outputHeight: 2000,
        outputBytes: 420_000,
        mode: "Fit",
        filter: "Lanczos3",
        orientationApplied: true,
        noOp: false,
        metadata: source.metadata,
      },
    };
    const props = renderPanel({ result });

    expect(screen.getByText("Image resized")).toBeInTheDocument();
    expect(screen.getByText(/3000×4000 → 1500×2000/)).toBeInTheDocument();
    expect(screen.getByText(/Fit · Lanczos3/)).toBeInTheDocument();
    expect(screen.getByText(/EXIF orientation applied/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Open image" }));
    expect(props.onOpen).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: /folder/i }));
    expect(props.onReveal).toHaveBeenCalledTimes(1);
    const back = screen.getByRole("button", { name: /Resize settings/ });
    fireEvent.click(back);
    expect(props.onBack).toHaveBeenCalledTimes(1);
  });

  it("reports exact-byte no-op results", () => {
    const result: ConversionResult = {
      pages: 1,
      bytesWritten: 3_500_000,
      name: "Quicklet-Resize-photo.jpg",
      directory: "/Users/me/Pictures",
      imageResize: {
        format: "jpeg",
        formatLabel: "JPEG",
        sourceWidth: 3000,
        sourceHeight: 4000,
        outputWidth: 3000,
        outputHeight: 4000,
        outputBytes: 3_500_000,
        mode: "Fit",
        filter: "Lanczos3",
        orientationApplied: false,
        noOp: true,
        metadata: source.metadata,
      },
    };
    renderPanel({ result });

    expect(screen.getByText("No resize needed")).toBeInTheDocument();
    expect(
      screen.getByText(/the exact original bytes were copied/),
    ).toBeInTheDocument();
  });
});
