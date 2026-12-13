import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ActionList } from "./ActionList";
import { FolderIcon } from "./icons";

describe("ActionList archive category", () => {
  it("shows Archive with Create ZIP enabled and Extract Archive disabled", () => {
    render(
      <ActionList
        category={{ id: "compress", label: "Archive", icon: FolderIcon, input: "any" }}
        actions={[
          {
            id: "archive.create_zip",
            label: "Create ZIP",
            description: "Create a ZIP archive from files and folders",
            enabled: true,
            input: null,
          },
          {
            id: "archive.extract",
            label: "Extract Archive",
            description: "Unpack an archive",
            enabled: false,
            input: null,
          },
        ]}
        loading={false}
        error={null}
        onSelect={vi.fn()}
        onBack={vi.fn()}
        onDismiss={vi.fn()}
      />,
    );

    expect(screen.getByRole("heading", { name: "Archive" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Create ZIP/ })).toBeEnabled();
    expect(screen.getByText("Extract Archive")).toBeInTheDocument();
    expect(screen.getByText("Soon")).toBeInTheDocument();
  });
});
