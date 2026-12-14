import {
  IMAGE_BACKGROUNDS,
  type CompressionPreset,
  type CropAlignment,
  type ImageBackground,
  type ImageCompressionSourceInfo,
  type ImageFormat,
  type ResizeFilter,
  type ResizeMode,
  type ResizePlan,
  type SplitMode,
} from "./actions";
import { parseDimension } from "./resize";

export type SettingsKey =
  | "imageFormat"
  | "imageCompression"
  | "imageResize"
  | "pdfCompression"
  | "pageSelection"
  | "split"
  | "rotate";

export type ResultKey =
  | "archive"
  | "imageResize"
  | "imageCompression"
  | "imageConvert"
  | "rotate"
  | "pageSelection"
  | "pdfCompression"
  | "split"
  | "merge"
  | "convertToPdf";

export type RunContext = {
  compressionPreset: CompressionPreset;
  imageFormat: ImageFormat | null;
  imageQuality: number;
  imageBackground: ImageBackground;
  imageCompressionSource: ImageCompressionSourceInfo | null;
  imageCompressionQuality: number;
  splitMode: SplitMode;
  splitRanges: string;
  pageSelection: string;
  rotateTurns: Record<number, number>;
  imageResizeMode: ResizeMode;
  imageResizeFilter: ResizeFilter;
  imageResizeWidth: string;
  imageResizeHeight: string;
  imageResizeKeepAspect: boolean;
  imageResizeCropAlignment: CropAlignment;
  imageResizePlan: ResizePlan | null;
};

export type ActionUiConfig = {
  picker: "files" | "files+folders";
  output: "file" | "directory";
  minFiles: number;
  fileNoun: string;
  continueLabel?: string;
  run: {
    command: string;
    args?: (context: RunContext) => Record<string, unknown>;
  };
  outputArgs?: (context: RunContext) => Record<string, unknown>;
  settings?: SettingsKey;
  result?: ResultKey;
  labels: {
    action: string;
    busy: string;
    retry: string;
    resultTitle: string;
    back: string;
  };
};

export const actionConfig: Record<string, ActionUiConfig> = {
  "images.convert_to_pdf": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "images",
    run: { command: "convert_to_pdf" },
    result: "convertToPdf",
    labels: {
      action: "Convert to PDF",
      busy: "Creating PDF…",
      retry: "Retry conversion",
      resultTitle: "PDF created",
      back: "Review files",
    },
  },
  "images.convert_format": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "image",
    continueLabel: "Choose format",
    run: {
      command: "convert_image",
      args: (context) => {
        const isJpeg = context.imageFormat === "jpeg";
        return {
          format: context.imageFormat,
          quality: isJpeg ? context.imageQuality : null,
          background: isJpeg
            ? IMAGE_BACKGROUNDS[context.imageBackground].hex
            : null,
        };
      },
    },
    outputArgs: (context) => ({
      preset: null,
      format: context.imageFormat,
    }),
    settings: "imageFormat",
    result: "imageConvert",
    labels: {
      action: "Convert Image",
      busy: "Converting image…",
      retry: "Retry conversion",
      resultTitle: "Image converted",
      back: "Conversion settings",
    },
  },
  "images.compress": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "image",
    continueLabel: "Compression settings",
    run: {
      command: "compress_image",
      args: (context) => ({
        quality:
          context.imageCompressionSource?.format === "jpeg"
            ? context.imageCompressionQuality
            : null,
      }),
    },
    settings: "imageCompression",
    result: "imageCompression",
    labels: {
      action: "Compress Image",
      busy: "Compressing image…",
      retry: "Retry compression",
      resultTitle: "Image compressed",
      back: "Compression settings",
    },
  },
  "images.resize": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "image",
    continueLabel: "Resize settings",
    run: {
      command: "resize_image",
      args: (context) => ({
        options: {
          mode: context.imageResizeMode,
          filter: context.imageResizeFilter,
          width: parseDimension(context.imageResizeWidth),
          height: parseDimension(context.imageResizeHeight),
          keepAspect: context.imageResizeKeepAspect,
          cropAlignment: context.imageResizeCropAlignment,
        },
      }),
    },
    settings: "imageResize",
    result: "imageResize",
    labels: {
      action: "Resize Image",
      busy: "Resizing image…",
      retry: "Retry resize",
      resultTitle: "Image resized",
      back: "Resize settings",
    },
  },
  "pdf.merge": {
    picker: "files",
    output: "file",
    minFiles: 2,
    fileNoun: "PDFs",
    run: { command: "merge_pdfs" },
    result: "merge",
    labels: {
      action: "Merge PDFs",
      busy: "Merging PDFs…",
      retry: "Retry merge",
      resultTitle: "PDF created",
      back: "Review files",
    },
  },
  "pdf.split": {
    picker: "files",
    output: "directory",
    minFiles: 1,
    fileNoun: "PDF",
    continueLabel: "Configure split",
    run: {
      command: "split_pdf",
      args: (context) => ({
        mode: context.splitMode,
        ranges: context.splitMode === "ranges" ? context.splitRanges : "",
      }),
    },
    settings: "split",
    result: "split",
    labels: {
      action: "Split PDF",
      busy: "Splitting PDF…",
      retry: "Retry split",
      resultTitle: "PDFs created",
      back: "Split settings",
    },
  },
  "pdf.compress": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "PDF",
    continueLabel: "Choose preset",
    run: {
      command: "compress_pdf",
      args: (context) => ({ preset: context.compressionPreset }),
    },
    outputArgs: (context) => ({
      preset: context.compressionPreset,
      format: null,
    }),
    settings: "pdfCompression",
    result: "pdfCompression",
    labels: {
      action: "Compress PDF",
      busy: "Compressing PDF…",
      retry: "Retry compression",
      resultTitle: "Compression complete",
      back: "Compression settings",
    },
  },
  "pdf.extract_pages": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "PDF",
    continueLabel: "Choose pages",
    run: {
      command: "extract_pages",
      args: (context) => ({ selection: context.pageSelection }),
    },
    settings: "pageSelection",
    result: "pageSelection",
    labels: {
      action: "Extract Pages",
      busy: "Extracting pages…",
      retry: "Retry extraction",
      resultTitle: "Pages extracted",
      back: "Page selection",
    },
  },
  "pdf.delete_pages": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "PDF",
    continueLabel: "Choose pages",
    run: {
      command: "delete_pages",
      args: (context) => ({ selection: context.pageSelection }),
    },
    settings: "pageSelection",
    result: "pageSelection",
    labels: {
      action: "Delete Pages",
      busy: "Deleting pages…",
      retry: "Retry deletion",
      resultTitle: "Pages deleted",
      back: "Page selection",
    },
  },
  "pdf.rotate_pages": {
    picker: "files",
    output: "file",
    minFiles: 1,
    fileNoun: "PDF",
    continueLabel: "Preview pages",
    run: {
      command: "rotate_pages",
      args: (context) => ({
        rotations: Object.entries(context.rotateTurns).map(([page, turns]) => ({
          page: Number(page),
          turns,
        })),
      }),
    },
    settings: "rotate",
    result: "rotate",
    labels: {
      action: "Rotate Pages",
      busy: "Rotating pages…",
      retry: "Retry rotation",
      resultTitle: "Pages rotated",
      back: "Page preview",
    },
  },
  "archive.create_zip": {
    picker: "files+folders",
    output: "file",
    minFiles: 1,
    fileNoun: "item",
    continueLabel: "Choose destination",
    run: { command: "create_zip" },
    result: "archive",
    labels: {
      action: "Create ZIP",
      busy: "Creating ZIP…",
      retry: "Retry ZIP creation",
      resultTitle: "ZIP created",
      back: "Files",
    },
  },
};
