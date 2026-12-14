import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { MenuWindow } from "./MenuWindow";
import type {
  ConversionResult,
  ImageCompressionSourceInfo,
  ImageResizeSourceInfo,
  ImageSourceInfo,
  PageSelectionPlan,
  PageSourceInfo,
  ResizePlan,
  RotateSourceInfo,
  SplitPlan,
  SplitSourceInfo,
} from "../lib/actions";
import type { InputSelection } from "../lib/input";
import {
  backendActions,
  categoryIdForAction,
} from "../test/actionRegistry";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

class FakeIntersectionObserver {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const metadata = {
  hasIcc: true,
  hasExif: true,
  hasXmp: false,
  hasIptc: false,
  preservedBytes: 120,
};

const imageSource: ImageSourceInfo = {
  name: "photo.png",
  format: "png",
  formatLabel: "PNG",
  width: 4000,
  height: 3000,
  bytes: 2_500_000,
  hasAlpha: true,
  orientation: 1,
  destinations: [
    {
      id: "jpeg",
      label: "JPEG",
      extension: "jpg",
      lossy: true,
      supportsAlpha: false,
    },
    {
      id: "webp",
      label: "WebP (Lossless)",
      extension: "webp",
      lossy: false,
      supportsAlpha: true,
    },
  ],
  defaultJpegQuality: 85,
  maxInputBytes: 100 * 1024 * 1024,
  maxDimension: 16_384,
  maxPixels: 50_000_000,
};

const imageCompressionSource: ImageCompressionSourceInfo = {
  name: "photo.jpg",
  format: "jpeg",
  formatLabel: "JPEG",
  width: 4000,
  height: 3000,
  bytes: 2_500_000,
  hasAlpha: false,
  orientation: 1,
  metadata,
  defaultJpegQuality: 82,
  maxInputBytes: 100 * 1024 * 1024,
  maxDimension: 16_384,
  maxPixels: 50_000_000,
};

const imageResizeSource: ImageResizeSourceInfo = {
  name: "photo.jpg",
  format: "jpeg",
  formatLabel: "JPEG",
  width: 4000,
  height: 3000,
  effectiveWidth: 4000,
  effectiveHeight: 3000,
  bytes: 2_500_000,
  hasAlpha: false,
  orientation: 1,
  metadata,
  maxInputBytes: 100 * 1024 * 1024,
  maxDimension: 16_384,
  maxPixels: 50_000_000,
  workingSetLimit: 64 * 1024 * 1024,
  jpegQuality: 90,
};

const splitSource: SplitSourceInfo = {
  name: "document.pdf",
  pages: 3,
  bytes: 300_000,
  maxPages: 2000,
  maxOutputs: 500,
  maxInputBytes: 2 * 1024 * 1024 * 1024,
};

const compressSource = {
  name: "document.pdf",
  pages: 3,
  bytes: 300_000,
  hasSignature: false,
  images: 2,
  maxPages: 2000,
  maxImages: 2000,
  maxInputBytes: 2 * 1024 * 1024 * 1024,
};

const pageSource: PageSourceInfo = {
  name: "document.pdf",
  pages: 3,
  bytes: 300_000,
  maxPages: 2000,
  maxRanges: 500,
  maxInputBytes: 2 * 1024 * 1024 * 1024,
};

const rotateSource: RotateSourceInfo = {
  name: "document.pdf",
  pages: 3,
  bytes: 300_000,
  rotations: [0, 0, 0],
  hasSignature: false,
  maxPages: 2000,
  maxInputBytes: 2 * 1024 * 1024 * 1024,
};

const splitPlan: SplitPlan = {
  pageCount: 3,
  outputs: [
    { name: "part-1.pdf", pages: [1] },
    { name: "part-2.pdf", pages: [2] },
    { name: "part-3.pdf", pages: [3] },
  ],
  excludedPages: [],
};

const resizePlan: ResizePlan = {
  mode: "fit",
  filter: "lanczos3",
  sourceWidth: 4000,
  sourceHeight: 3000,
  targetWidth: 4000,
  targetHeight: 3000,
  resizedWidth: 4000,
  resizedHeight: 3000,
  outputWidth: 4000,
  outputHeight: 3000,
  crop: null,
  requiresResampling: false,
  estimatedWorkingBytes: 1024,
};

const pagePlanFor = (mode: "extract" | "delete"): PageSelectionPlan => ({
  mode,
  pageCount: 3,
  selectedPages: mode === "extract" ? [1, 2] : [2],
  outputPages: mode === "extract" ? [1, 2] : [1, 3],
  outputCount: 2,
});

function selectionFor(actionId: string): InputSelection {
  const single = (name: string, extension: string, kind: string) => ({
    id: 1,
    name,
    extension,
    kind,
    size: 1000,
    isDirectory: false,
  });
  if (actionId === "pdf.merge") {
    return {
      actionId,
      files: [
        { ...single("a.pdf", "pdf", "PDF document"), id: 1, name: "a.pdf" },
        { ...single("b.pdf", "pdf", "PDF document"), id: 2, name: "b.pdf" },
      ],
      limit: 8,
      duplicates: 0,
      limitSkipped: 0,
      rejected: 0,
      acceptsFolders: false,
    };
  }
  if (actionId === "archive.create_zip") {
    return {
      actionId,
      files: [
        {
          id: 1,
          name: "folder",
          extension: null,
          kind: "Folder",
          size: null,
          isDirectory: true,
        },
        single("note.txt", "txt", "TXT file"),
      ],
      limit: 500,
      duplicates: 0,
      limitSkipped: 0,
      rejected: 0,
      acceptsFolders: true,
    };
  }
  if (actionId.startsWith("images.")) {
    return {
      actionId,
      files: [single("photo.png", "png", "PNG image")],
      limit: actionId === "images.convert_to_pdf" ? 8 : 1,
      duplicates: 0,
      limitSkipped: 0,
      rejected: 0,
      acceptsFolders: false,
    };
  }
  return {
    actionId,
    files: [single("document.pdf", "pdf", "PDF document")],
    limit:
      actionId === "pdf.split" ||
      actionId === "pdf.compress" ||
      actionId === "pdf.extract_pages" ||
      actionId === "pdf.delete_pages" ||
      actionId === "pdf.rotate_pages"
        ? 1
        : 8,
    duplicates: 0,
    limitSkipped: 0,
    rejected: 0,
    acceptsFolders: false,
  };
}

const results: Record<string, ConversionResult> = {
  "images.convert_to_pdf": {
    pages: 1,
    bytesWritten: 420_000,
    name: "convert-to-pdf-result.pdf",
    directory: "/tmp/out",
  },
  "images.convert_format": {
    pages: 1,
    bytesWritten: 420_000,
    name: "converted.jpg",
    directory: "/tmp/out",
    image: {
      format: "jpeg",
      formatLabel: "JPEG",
      width: 4000,
      height: 3000,
      hadAlpha: true,
      flattened: true,
    },
  },
  "images.compress": {
    pages: 1,
    bytesWritten: 420_000,
    name: "compressed.jpg",
    directory: "/tmp/out",
    imageCompression: {
      format: "jpeg",
      formatLabel: "JPEG",
      width: 4000,
      height: 3000,
      originalBytes: 2_000_000,
      outputBytes: 1_500_000,
      savedBytes: 500_000,
      reductionPercent: 25,
      status: "reduced",
      hadAlpha: false,
      jpegQuality: 82,
      metadata,
    },
  },
  "images.resize": {
    pages: 1,
    bytesWritten: 420_000,
    name: "resized.jpg",
    directory: "/tmp/out",
    imageResize: {
      format: "jpeg",
      formatLabel: "JPEG",
      sourceWidth: 4000,
      sourceHeight: 3000,
      outputWidth: 2000,
      outputHeight: 1500,
      outputBytes: 420_000,
      mode: "fit",
      filter: "lanczos3",
      orientationApplied: false,
      noOp: false,
      metadata,
    },
  },
  "pdf.merge": {
    pages: 2,
    bytesWritten: 420_000,
    name: "merge-result.pdf",
    directory: "/tmp/out",
  },
  "pdf.split": {
    pages: 2,
    bytesWritten: 200_000,
    name: "2 PDFs",
    directory: "/tmp/out",
    files: [
      { name: "part-1.pdf", pages: 1, bytesWritten: 100_000 },
      { name: "part-2.pdf", pages: 1, bytesWritten: 100_000 },
    ],
  },
  "pdf.compress": {
    pages: 2,
    bytesWritten: 420_000,
    name: "compress-result.pdf",
    directory: "/tmp/out",
    compression: {
      originalBytes: 2_000_000,
      outputBytes: 1_500_000,
      savedBytes: 500_000,
      reductionPercent: 25,
      preset: "balanced",
      status: "reduced",
      imagesRecompressed: 2,
      imagesSkipped: 0,
    },
  },
  "pdf.extract_pages": {
    pages: 2,
    bytesWritten: 420_000,
    name: "extract-result.pdf",
    directory: "/tmp/out",
  },
  "pdf.delete_pages": {
    pages: 2,
    bytesWritten: 420_000,
    name: "delete-result.pdf",
    directory: "/tmp/out",
  },
  "pdf.rotate_pages": {
    pages: 2,
    bytesWritten: 420_000,
    name: "rotate-result.pdf",
    directory: "/tmp/out",
  },
  "archive.create_zip": {
    pages: 6,
    bytesWritten: 420_000,
    name: "Archive.zip",
    directory: "/tmp/out",
    archive: {
      entries: 6,
      skipped: 3,
      inputBytes: 2_000_000,
      outputBytes: 420_000,
    },
  },
};

type CharacterizedAction = {
  id: string;
  categoryLabel: string;
  actionLabel: string;
  continueLabel: string;
  settingsMarker: string | null;
  picker: "files" | "files+folders";
  output: "file" | "directory";
  chooseArgs: Record<string, unknown> | null;
  runCommand: string;
  runArgs: Record<string, unknown> | null;
  resultTitle: string;
  resultMarker: string;
};

const characterizedActions: CharacterizedAction[] = [
  {
    id: "images.convert_to_pdf",
    categoryLabel: "Images",
    actionLabel: "Convert to PDF",
    continueLabel: "Review order",
    settingsMarker: null,
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "convert_to_pdf",
    runArgs: null,
    resultTitle: "PDF created",
    resultMarker: "convert-to-pdf-result.pdf",
  },
  {
    id: "images.convert_format",
    categoryLabel: "Images",
    actionLabel: "Convert Image",
    continueLabel: "Choose format",
    settingsMarker: "Convert to",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: "jpeg" },
    runCommand: "convert_image",
    runArgs: { format: "jpeg", quality: 85, background: "#ffffff" },
    resultTitle: "Image converted",
    resultMarker: "Transparent areas were filled with white.",
  },
  {
    id: "images.compress",
    categoryLabel: "Images",
    actionLabel: "Compress Image",
    continueLabel: "Compression settings",
    settingsMarker: "JPEG quality",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "compress_image",
    runArgs: { quality: 82 },
    resultTitle: "Image compressed",
    resultMarker: "25.0%",
  },
  {
    id: "images.resize",
    categoryLabel: "Images",
    actionLabel: "Resize Image",
    continueLabel: "Resize settings",
    settingsMarker: "Resize settings",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "resize_image",
    runArgs: {
      options: {
        mode: "fit",
        filter: "lanczos3",
        width: 4000,
        height: 3000,
        keepAspect: true,
        cropAlignment: "center",
      },
    },
    resultTitle: "Image resized",
    resultMarker: "fit · lanczos3",
  },
  {
    id: "pdf.merge",
    categoryLabel: "PDF",
    actionLabel: "Merge PDFs",
    continueLabel: "Review order",
    settingsMarker: null,
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "merge_pdfs",
    runArgs: null,
    resultTitle: "PDF created",
    resultMarker: "merge-result.pdf",
  },
  {
    id: "pdf.split",
    categoryLabel: "PDF",
    actionLabel: "Split PDF",
    continueLabel: "Configure split",
    settingsMarker: "Split settings",
    picker: "files",
    output: "directory",
    chooseArgs: null,
    runCommand: "split_pdf",
    runArgs: { mode: "every", ranges: "" },
    resultTitle: "PDFs created",
    resultMarker: "part-1.pdf",
  },
  {
    id: "pdf.compress",
    categoryLabel: "PDF",
    actionLabel: "Compress PDF",
    continueLabel: "Choose preset",
    settingsMarker: "Balanced",
    picker: "files",
    output: "file",
    chooseArgs: { preset: "balanced", format: null },
    runCommand: "compress_pdf",
    runArgs: { preset: "balanced" },
    resultTitle: "Compression complete",
    resultMarker: "Images recompressed",
  },
  {
    id: "pdf.extract_pages",
    categoryLabel: "PDF",
    actionLabel: "Extract Pages",
    continueLabel: "Choose pages",
    settingsMarker: "Page selection",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "extract_pages",
    runArgs: { selection: "1-2" },
    resultTitle: "Pages extracted",
    resultMarker: "extract-result.pdf",
  },
  {
    id: "pdf.delete_pages",
    categoryLabel: "PDF",
    actionLabel: "Delete Pages",
    continueLabel: "Choose pages",
    settingsMarker: "Page selection",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "delete_pages",
    runArgs: { selection: "2" },
    resultTitle: "Pages deleted",
    resultMarker: "delete-result.pdf",
  },
  {
    id: "pdf.rotate_pages",
    categoryLabel: "PDF",
    actionLabel: "Rotate Pages",
    continueLabel: "Preview pages",
    settingsMarker: "Preview pages",
    picker: "files",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "rotate_pages",
    runArgs: {
      rotations: [
        { page: 1, turns: 1 },
        { page: 2, turns: 1 },
        { page: 3, turns: 1 },
      ],
    },
    resultTitle: "Pages rotated",
    resultMarker: "rotate-result.pdf",
  },
  {
    id: "archive.create_zip",
    categoryLabel: "Archive",
    actionLabel: "Create ZIP",
    continueLabel: "Choose destination",
    settingsMarker: null,
    picker: "files+folders",
    output: "file",
    chooseArgs: { preset: null, format: null },
    runCommand: "create_zip",
    runArgs: null,
    resultTitle: "ZIP created",
    resultMarker: "6 entries",
  },
];

let activeActionId = "";

function actionById(id: string) {
  const action = backendActions.find((item) => item.id === id);
  if (!action) throw new Error(`Unknown action ${id}`);
  return action;
}

beforeEach(() => {
  activeActionId = "";
  invokeMock.mockReset();
  Object.defineProperty(URL, "createObjectURL", {
    configurable: true,
    value: vi.fn(() => "blob:preview"),
  });
  Object.defineProperty(URL, "revokeObjectURL", {
    configurable: true,
    value: vi.fn(),
  });
  vi.stubGlobal("IntersectionObserver", FakeIntersectionObserver);
  invokeMock.mockImplementation(
    async (command: string, args?: Record<string, unknown>) => {
      switch (command) {
        case "get_operation_progress":
          return null;
        case "get_category_actions":
          return backendActions.filter(
            (action) =>
              categoryIdForAction(action.id) ===
              (args?.categoryId as string),
          );
        case "start_action":
          activeActionId = args?.actionId as string;
          return actionById(activeActionId);
        case "get_input":
        case "pick_input_files":
        case "pick_input_folder":
          return selectionFor(activeActionId);
        case "inspect_image_source":
          return imageSource;
        case "inspect_image_compression_source":
          return imageCompressionSource;
        case "inspect_image_resize_source":
          return imageResizeSource;
        case "inspect_split_source":
          return splitSource;
        case "inspect_compress_source":
          return compressSource;
        case "inspect_page_source":
          return pageSource;
        case "inspect_rotate_source":
          return rotateSource;
        case "plan_split":
          return splitPlan;
        case "plan_image_resize":
          return resizePlan;
        case "plan_page_selection":
          return pagePlanFor(
            activeActionId === "pdf.extract_pages" ? "extract" : "delete",
          );
        case "render_pdf_thumbnails":
          return {
            pageCount: 3,
            thumbnails: (
              args?.requests as Array<{ page: number; turns: number }>
            ).map((request) => ({
              page: request.page,
              sourceRotation: 0,
              effectiveRotation: request.turns * 90,
              width: 240,
              height: 320,
              pngBase64: "iVBORw0KGgo=",
            })),
          };
        case "choose_output":
          return { name: `${activeActionId}-output`, directory: "/tmp/out" };
        case "choose_output_directory":
          return { directory: "/tmp/out" };
        case "convert_to_pdf":
        case "convert_image":
        case "compress_image":
        case "resize_image":
        case "merge_pdfs":
        case "split_pdf":
        case "compress_pdf":
        case "extract_pages":
        case "delete_pages":
        case "rotate_pages":
        case "create_zip":
          return results[activeActionId];
        default:
          return null;
      }
    },
  );
});

describe("MenuWindow action characterization", () => {
  it.each(characterizedActions)(
    "$id",
    async (testCase) => {
      render(<MenuWindow />);

      fireEvent.click(
        screen.getByRole("button", {
          name: `${testCase.categoryLabel} (prototype action)`,
        }),
      );
      fireEvent.click(
        await screen.findByRole("button", {
          name: new RegExp(`^${testCase.actionLabel}`),
        }),
      );

      const filePickerButton = await screen.findByRole("button", {
        name: "Replace files",
      });
      fireEvent.click(filePickerButton);
      expect(invokeMock).toHaveBeenCalledWith("pick_input_files", {
        append: false,
      });
      await waitFor(() => expect(filePickerButton).toBeEnabled());

      const addFolder = screen.queryByRole("button", { name: "Add folder" });
      if (testCase.picker === "files+folders") {
        expect(addFolder).not.toBeNull();
        fireEvent.click(addFolder!);
        expect(invokeMock).toHaveBeenCalledWith("pick_input_folder", {
          append: true,
        });
        await waitFor(() => expect(addFolder).toBeEnabled());
      } else {
        expect(addFolder).toBeNull();
      }

      const continueButton = screen.getByRole("button", {
        name: testCase.continueLabel,
      });
      await waitFor(() => expect(continueButton).toBeEnabled());
      fireEvent.click(continueButton);

      if (testCase.settingsMarker !== null) {
        expect(
          await screen.findByText(testCase.settingsMarker),
        ).toBeInTheDocument();
      }

      if (testCase.id === "images.convert_format") {
        fireEvent.click(screen.getByRole("button", { name: /^JPEG/ }));
        fireEvent.click(screen.getByRole("button", { name: "Choose output" }));
      } else if (testCase.id === "images.resize") {
        await waitFor(
          () =>
            expect(
              screen.getByRole("button", { name: "Choose output" }),
            ).toBeEnabled(),
          { timeout: 2000 },
        );
        fireEvent.click(screen.getByRole("button", { name: "Choose output" }));
      } else if (testCase.id === "pdf.split") {
        await waitFor(
          () =>
            expect(
              screen.getByRole("button", { name: "Choose output folder" }),
            ).toBeEnabled(),
          { timeout: 2000 },
        );
        fireEvent.click(
          screen.getByRole("button", { name: "Choose output folder" }),
        );
      } else if (
        testCase.id === "pdf.extract_pages" ||
        testCase.id === "pdf.delete_pages"
      ) {
        fireEvent.change(
          screen.getByLabelText(
            testCase.id === "pdf.extract_pages"
              ? "Pages to extract"
              : "Pages to remove",
          ),
          {
            target: {
              value: testCase.id === "pdf.extract_pages" ? "1-2" : "2",
            },
          },
        );
        await waitFor(
          () =>
            expect(
              screen.getByRole("button", { name: "Choose output" }),
            ).toBeEnabled(),
          { timeout: 2000 },
        );
        fireEvent.click(screen.getByRole("button", { name: "Choose output" }));
      } else if (testCase.id === "pdf.rotate_pages") {
        fireEvent.click(screen.getByRole("button", { name: "Select all" }));
        fireEvent.click(
          screen.getByRole("button", { name: "Rotate 90° clockwise" }),
        );
        fireEvent.click(
          screen.getByRole("button", { name: "Review and save" }),
        );
      } else if (testCase.settingsMarker !== null) {
        fireEvent.click(screen.getByRole("button", { name: "Choose output" }));
      } else if (testCase.id !== "archive.create_zip") {
        fireEvent.click(screen.getByRole("button", { name: "Choose output" }));
      }

      await screen.findByText("Save to");

      if (testCase.output === "directory") {
        fireEvent.click(
          screen.getByRole("button", { name: "Choose output folder" }),
        );
        expect(invokeMock).toHaveBeenCalledWith("choose_output_directory");
      } else {
        fireEvent.click(
          screen.getByRole("button", { name: "Choose destination" }),
        );
        expect(invokeMock).toHaveBeenCalledWith(
          "choose_output",
          testCase.chooseArgs,
        );
      }

      const runButton = await screen.findByRole("button", {
        name: testCase.actionLabel,
      });
      await waitFor(() => expect(runButton).toBeEnabled());
      fireEvent.click(runButton);

      expect(
        await screen.findByRole("heading", { name: testCase.resultTitle }),
      ).toBeInTheDocument();
      const marker = testCase.resultMarker.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      expect(screen.getByText(new RegExp(marker))).toBeInTheDocument();
      if (testCase.runArgs === null) {
        expect(invokeMock).toHaveBeenCalledWith(testCase.runCommand);
      } else {
        expect(invokeMock).toHaveBeenCalledWith(
          testCase.runCommand,
          testCase.runArgs,
        );
      }
    },
    10000,
  );
});
