import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { OutputPanel } from "./OutputPanel";
import type { ConversionResult } from "../lib/actions";

function renderPanel(
  overrides: Partial<React.ComponentProps<typeof OutputPanel>> = {},
) {
  const props = {
    category: null,
    actionLabel: "Create ZIP",
    selection: {
      actionId: "archive.create_zip",
      files: [
        {
          id: 1,
          name: "folder",
          extension: null,
          kind: "Folder",
          size: null,
          isDirectory: true,
        },
        {
          id: 2,
          name: "notes.txt",
          extension: "txt",
          kind: "TXT file",
          size: 120,
          isDirectory: false,
        },
      ],
      limit: 500,
      duplicates: 0,
      limitSkipped: 0,
      rejected: 0,
      acceptsFolders: true,
    },
    output: { name: "Archive.zip", directory: "/Users/me/Documents" },
    outputDirectory: null,
    isChoosing: false,
    isConverting: false,
    isMerge: false,
    isSplit: false,
    isCompress: false,
    isImageConvert: false,
    isImageCompress: false,
    isImageResize: false,
    isArchiveCreate: true,
    imageSource: null,
    imageFormat: null,
    imageQuality: 85,
    imageBackground: "white" as const,
    imageCompressionSource: null,
    imageCompressionQuality: 85,
    imageResizeSource: null,
    imageResizePlan: null,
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

describe("OutputPanel for ZIP creation", () => {
  it("shows the archive settings before creation", () => {
    const props = renderPanel();
    expect(screen.getByText("ZIP")).toBeInTheDocument();
    expect(screen.getByText("Exclude and count")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Create ZIP" }));
    expect(props.onConvert).toHaveBeenCalledTimes(1);
  });

  it("formats byte progress in readable units", () => {
    renderPanel({
      isConverting: true,
      progress: {
        operationId: "archive.create_zip:1",
        status: "running",
        stage: "archiving",
        message: "Creating archive",
        determinate: true,
        completed: 67_108_864,
        total: 981_452_508,
        unit: "bytes",
      },
    });

    expect(screen.getByText("64 MB / 936 MB")).toBeInTheDocument();
    expect(screen.queryByText(/67108864/)).toBeNull();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });

  it("shows entry and skipped counts in the result", () => {
    const result: ConversionResult = {
      pages: 6,
      bytesWritten: 420_000,
      name: "Archive.zip",
      directory: "/Users/me/Documents",
      archive: {
        entries: 6,
        skipped: 3,
        inputBytes: 2_000_000,
        outputBytes: 420_000,
      },
    };
    const props = renderPanel({ result });

    expect(screen.getByText("ZIP created")).toBeInTheDocument();
    expect(screen.getByText(/6 entries/)).toBeInTheDocument();
    expect(screen.getByText(/Skipped 3 items/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Open ZIP" }));
    expect(props.onOpen).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: /Files/ })).toBeInTheDocument();
  });
});
