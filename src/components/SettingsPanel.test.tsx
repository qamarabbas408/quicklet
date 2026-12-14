import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { MenuWindow } from "./MenuWindow";
import { OutputPanel } from "./OutputPanel";
import { SettingsPanel } from "./SettingsPanel";
import {
  DEFAULT_SETTINGS,
  afterSaveCommand,
  type SettingsResponse,
} from "../lib/settings";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: invokeMock,
  isTauri: () => true,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const defaultSettings: SettingsResponse = DEFAULT_SETTINGS;

function renderPanel(settings: SettingsResponse = defaultSettings) {
  const onUpdateOutput = vi.fn(async () => ({}));
  const onChooseFixedFolder = vi.fn(async () => null);
  const onBack = vi.fn();
  const onDismiss = vi.fn();
  render(
    <SettingsPanel
      settings={settings}
      onUpdateOutput={onUpdateOutput}
      onChooseFixedFolder={onChooseFixedFolder}
      onBack={onBack}
      onDismiss={onDismiss}
    />,
  );
  return { onUpdateOutput, onChooseFixedFolder, onBack, onDismiss };
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (command: string) => {
    if (command === "get_settings") return defaultSettings;
    if (command === "get_operation_progress") return null;
    return null;
  });
});

describe("SettingsPanel", () => {
  it("opens directly from the radial Settings button without a sub-menu", async () => {
    render(<MenuWindow />);
    fireEvent.click(
      screen.getByRole("button", { name: "Settings (prototype action)" }),
    );

    expect(
      await screen.findByRole("heading", { name: "Settings" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Output" })).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "About" })).toBeInTheDocument();
    expect(screen.queryByText("Choose an action")).toBeNull();
    expect(
      invokeMock.mock.calls.some(
        ([command, args]) =>
          command === "get_category_actions" &&
          (args as { categoryId?: string })?.categoryId === "settings",
      ),
    ).toBe(false);
  });

  it("switches between Output and About tabs", () => {
    renderPanel();
    expect(screen.getByText("Where to save")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "About" }));
    expect(screen.getByText(/Version /)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Output" }));
    expect(screen.getByText("Where to save")).toBeInTheDocument();
  });

  it("updates save location and after-save settings with typed patches", async () => {
    const { onUpdateOutput } = renderPanel();
    fireEvent.click(screen.getByLabelText(/Same folder as the original/));
    await waitFor(() =>
      expect(onUpdateOutput).toHaveBeenCalledWith({
        saveLocation: "sourceFolder",
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: /Show in (Finder|Explorer)/ }));
    await waitFor(() =>
      expect(onUpdateOutput).toHaveBeenCalledWith({ afterSave: "reveal" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Open the file" }));
    await waitFor(() =>
      expect(onUpdateOutput).toHaveBeenCalledWith({ afterSave: "open" }),
    );
    fireEvent.click(screen.getByRole("button", { name: "Do nothing" }));
    await waitFor(() =>
      expect(onUpdateOutput).toHaveBeenCalledWith({ afterSave: "nothing" }),
    );
  });

  it("chooses a fixed folder and keeps the previous choice when cancelled", async () => {
    const settings: SettingsResponse = {
      ...defaultSettings,
      output: {
        saveLocation: "sourceFolder",
        fixedFolder: null,
        afterSave: "nothing",
      },
    };
    const { onUpdateOutput, onChooseFixedFolder } = renderPanel(settings);
    fireEvent.click(screen.getByRole("button", { name: "Choose…" }));
    await waitFor(() => expect(onChooseFixedFolder).toHaveBeenCalledTimes(1));
    expect(screen.getByLabelText(/Same folder as the original/)).toBeChecked();
    expect(onUpdateOutput).not.toHaveBeenCalled();

    fireEvent.click(screen.getByLabelText(/Always this folder/));
    await waitFor(() => expect(onChooseFixedFolder).toHaveBeenCalledTimes(2));
    expect(screen.getByLabelText(/Same folder as the original/)).toBeChecked();
  });

  it("Choose… invokes choose_fixed_output_folder and keeps Ask when cancelled", async () => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_settings") return defaultSettings;
      if (command === "choose_fixed_output_folder") return null;
      if (command === "get_operation_progress") return null;
      return null;
    });
    render(<MenuWindow />);
    fireEvent.click(
      screen.getByRole("button", { name: "Settings (prototype action)" }),
    );
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.click(screen.getByRole("button", { name: "Choose…" }));
    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("choose_fixed_output_folder"),
    );
    expect(screen.getByLabelText(/Ask every time/)).toBeChecked();
  });

  it("shows the unavailable fixed-folder note", () => {
    renderPanel({
      ...defaultSettings,
      fixedFolderAvailable: false,
      output: {
        saveLocation: "fixedFolder",
        fixedFolder: "/Volumes/USB/Quicklet Output",
        afterSave: "nothing",
      },
    });
    expect(
      screen.getByText(
        "Folder unavailable — Quicklet will ask where to save",
      ),
    ).toBeInTheDocument();
  });
});

describe("Output step for non-Ask settings", () => {
  function renderOutputPanel(saveLocation: "sourceFolder" | "fixedFolder") {
    const onChooseOutput = vi.fn();
    render(
      <OutputPanel
        actionId="images.convert_to_pdf"
        category={null}
        actionLabel="Convert to PDF"
        selection={{
          actionId: "images.convert_to_pdf",
          files: [
            {
              id: 1,
              name: "photo.png",
              extension: "png",
              kind: "PNG image",
              size: 100,
              isDirectory: false,
            },
          ],
          limit: 8,
          duplicates: 0,
          limitSkipped: 0,
          rejected: 0,
          acceptsFolders: false,
        }}
        output={{ name: "result.pdf", directory: "/Users/me/Documents" }}
        outputDirectory={null}
        outputSettings={{
          saveLocation,
          fixedFolder: saveLocation === "fixedFolder" ? "/Users/me/Documents" : null,
          afterSave: "nothing",
        }}
        fallbackReason="The output folder is not writable."
        isChoosing={false}
        isConverting={false}
        imageSource={null}
        imageFormat={null}
        imageQuality={85}
        imageBackground="white"
        imageCompressionSource={null}
        imageCompressionQuality={85}
        imageResizeSource={null}
        imageResizePlan={null}
        compressionPreset="balanced"
        compressSource={null}
        pageSelectionMode={null}
        pagePlan={null}
        rotateSource={null}
        rotateTurns={{}}
        splitMode="every"
        splitPlan={null}
        progress={null}
        result={null}
        error={null}
        resultError={null}
        isCancellingOperation={false}
        onChooseOutput={onChooseOutput}
        onConvert={vi.fn()}
        onCancelOperation={vi.fn()}
        onReveal={vi.fn()}
        onOpen={vi.fn()}
        onOpenFolder={vi.fn()}
        onBack={vi.fn()}
        onDismiss={vi.fn()}
      />,
    );
    return onChooseOutput;
  }

  it("shows Save, Saving to, Choose location and fallback reason", () => {
    const onChooseOutput = renderOutputPanel("sourceFolder");
    expect(screen.getByRole("button", { name: "Save" })).toBeInTheDocument();
    expect(screen.getByText(/Saving to Documents/)).toBeInTheDocument();
    expect(
      screen.getByText("The output folder is not writable."),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Choose location…" }));
    expect(onChooseOutput).toHaveBeenCalledWith(true);
  });
});

describe("afterSaveCommand", () => {
  it("maps after-save actions and Split open to reveal", () => {
    expect(afterSaveCommand("nothing", "file")).toBeNull();
    expect(afterSaveCommand("reveal", "file")).toBe("reveal_output");
    expect(afterSaveCommand("open", "file")).toBe("open_output");
    expect(afterSaveCommand("reveal", "directory")).toBe("reveal_output");
    expect(afterSaveCommand("open", "directory")).toBe("reveal_output");
  });
});

describe("MenuWindow after-save handler", () => {
  const action = {
    id: "images.convert_to_pdf",
    label: "Convert to PDF",
    description: "Turn images into a PDF document",
    enabled: true,
    input: "images",
  };
  const selection = {
    actionId: "images.convert_to_pdf",
    files: [
      {
        id: 1,
        name: "photo.png",
        extension: "png",
        kind: "PNG image",
        size: 100,
        isDirectory: false,
      },
    ],
    limit: 8,
    duplicates: 0,
    limitSkipped: 0,
    rejected: 0,
    acceptsFolders: false,
  };
  const result = {
    pages: 1,
    bytesWritten: 100,
    name: "result.pdf",
    directory: "/Users/me/Documents",
  };

  it.each([
    ["nothing", []],
    ["reveal", ["reveal_output"]],
    ["open", ["open_output"]],
  ] as const)("runs after-save %s", async (afterSave, expectedCommands) => {
    invokeMock.mockImplementation(async (command: string) => {
      if (command === "get_settings") {
        return {
          ...defaultSettings,
          output: {
            saveLocation: "sourceFolder",
            fixedFolder: null,
            afterSave,
          },
        };
      }
      if (command === "get_category_actions") return [action];
      if (command === "start_action") return action;
      if (command === "get_input") return selection;
      if (command === "choose_output") {
        return { name: "result.pdf", directory: "/Users/me/Documents" };
      }
      if (command === "convert_to_pdf") return result;
      if (command === "get_operation_progress") return null;
      return null;
    });

    render(<MenuWindow />);
    fireEvent.click(
      screen.getByRole("button", { name: "Images (prototype action)" }),
    );
    fireEvent.click(
      await screen.findByRole("button", { name: /^Convert to PDF/ }),
    );
    const continueButton = await screen.findByRole("button", {
      name: "Review order",
    });
    await waitFor(() => expect(continueButton).toBeEnabled());
    fireEvent.click(continueButton);
    fireEvent.click(
      await screen.findByRole("button", { name: "Choose output" }),
    );
    const saveButton = await screen.findByRole("button", { name: "Save" });
    await waitFor(() => expect(saveButton).toBeEnabled());
    fireEvent.click(saveButton);
    expect(
      await screen.findByRole("heading", { name: "PDF created" }),
    ).toBeInTheDocument();

    for (const command of ["reveal_output", "open_output"]) {
      const called = invokeMock.mock.calls.some(
        ([calledCommand]) => calledCommand === command,
      );
      expect(called, `${command} call`).toBe(
        (expectedCommands as readonly string[]).includes(command),
      );
    }
  });
});
