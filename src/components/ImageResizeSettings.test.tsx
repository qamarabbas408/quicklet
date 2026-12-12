import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ImageResizeSettings } from "./ImageResizeSettings";
import type {
  ImageResizeSourceInfo,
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

function renderSettings(
  overrides: Partial<React.ComponentProps<typeof ImageResizeSettings>> = {},
) {
  const props = {
    source,
    mode: "fit" as const,
    filter: "lanczos3" as const,
    width: "1500",
    height: "2000",
    keepAspect: true,
    cropAlignment: "center" as const,
    preset: "custom" as const,
    plan,
    planError: null,
    isPlanning: false,
    onModeChange: vi.fn(),
    onFilterChange: vi.fn(),
    onWidthChange: vi.fn(),
    onHeightChange: vi.fn(),
    onKeepAspectChange: vi.fn(),
    onPresetChange: vi.fn(),
    onCropAlignmentChange: vi.fn(),
    onBack: vi.fn(),
    onContinue: vi.fn(),
    onDismiss: vi.fn(),
    ...overrides,
  };
  render(<ImageResizeSettings {...props} />);
  return props;
}

describe("ImageResizeSettings", () => {
  it("shows effective dimensions, output preview and resize disclosures", () => {
    renderSettings();

    expect(
      screen.getByText(/3000×4000 displayed \(4000×3000 stored\)/),
    ).toBeInTheDocument();
    expect(screen.getByText("1500×2000")).toBeInTheDocument();
    expect(screen.getByText(/JPEG resizing re-encodes at quality 90/)).toBeInTheDocument();
    expect(screen.getByText(/EXIF orientation is applied once/)).toBeInTheDocument();
    expect(screen.getByText(/Embedded EXIF thumbnails/)).toBeInTheDocument();
  });

  it("switches modes and shows Crop-only alignment controls", () => {
    const props = renderSettings({ mode: "crop" });
    const cropGroup = screen.getByRole("group", { name: "Crop alignment" });
    expect(cropGroup).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /Top|Center|Bottom|Left|Right/ }).length).toBeGreaterThanOrEqual(9);
    fireEvent.click(screen.getByRole("button", { name: "Bottom right" }));
    expect(props.onCropAlignmentChange).toHaveBeenCalledWith("bottom-right");
    expect(screen.getByText(/Crop fills the target size/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Fit" }));
    expect(props.onModeChange).toHaveBeenCalledWith("fit");
    fireEvent.click(screen.getByRole("button", { name: "Stretch" }));
    expect(props.onModeChange).toHaveBeenCalledWith("stretch");
  });

  it("warns when Stretch is selected", () => {
    renderSettings({ mode: "stretch", keepAspect: false });
    expect(
      screen.getByText(/Stretch forces exact dimensions/),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Lock aspect ratio" }),
    ).toBeDisabled();
  });

  it("handles aspect lock, dimensions and presets", () => {
    const props = renderSettings();

    fireEvent.change(screen.getByLabelText("Width"), {
      target: { value: "1200" },
    });
    expect(props.onWidthChange).toHaveBeenCalledWith("1200");
    fireEvent.change(screen.getByLabelText("Height"), {
      target: { value: "1600" },
    });
    expect(props.onHeightChange).toHaveBeenCalledWith("1600");
    fireEvent.click(screen.getByRole("button", { name: "Lock aspect ratio" }));
    expect(props.onKeepAspectChange).toHaveBeenCalledWith(false);

    fireEvent.click(screen.getByRole("button", { name: "50%" }));
    expect(props.onPresetChange).toHaveBeenCalledWith("50");
    fireEvent.click(screen.getByRole("button", { name: "Custom" }));
    expect(props.onPresetChange).toHaveBeenCalledWith("custom");
  });

  it("selects all resampling filters and reports the selected value", () => {
    const props = renderSettings();
    const select = screen.getByRole("combobox", { name: "Resampling filter" });
    expect(screen.getByRole("option", { name: "Nearest" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Triangle" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Catmull-Rom" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Gaussian" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Lanczos3" })).toBeInTheDocument();

    fireEvent.change(select, { target: { value: "catmull-rom" } });
    expect(props.onFilterChange).toHaveBeenCalledWith("catmull-rom");
  });

  it("disables execution while planning", () => {
    renderSettings({ isPlanning: true });
    expect(screen.getByRole("button", { name: "Choose output" })).toBeDisabled();
    expect(screen.getByText("Calculating…")).toBeInTheDocument();
  });

  it("disables execution when the plan is invalid", () => {
    renderSettings({
      plan: null,
      planError: "The requested size exceeds the limit.",
    });
    expect(screen.getByRole("alert")).toHaveTextContent(
      "The requested size exceeds the limit.",
    );
    expect(screen.getByRole("button", { name: "Choose output" })).toBeDisabled();
  });

  it("explains exact-byte no-op behavior", () => {
    renderSettings({
      source: { ...source, orientation: 1, width: 1500, height: 2000 },
      plan: { ...plan, requiresResampling: false },
    });
    expect(
      screen.getByText(/No geometry change: the exact original bytes will be copied/),
    ).toBeInTheDocument();
  });
});
