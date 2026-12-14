import { describe, expect, it } from "vitest";
import { actionConfig } from "./actionConfig";
import {
  backendActions,
  enabledBackendActions,
} from "../test/actionRegistry";

describe("actionConfig", () => {
  it("covers every enabled processing action from the backend registry", () => {
    const expectedIds = enabledBackendActions
      .map((action) => action.id)
      .filter((id) => id !== "settings.about");

    expect(expectedIds).toHaveLength(11);
    for (const id of expectedIds) {
      expect(actionConfig[id], `missing config for ${id}`).toBeDefined();
    }

    const configuredIds = Object.keys(actionConfig).sort();
    expect(configuredIds).toEqual([...expectedIds].sort());

    const enabledIds = new Set(
      backendActions.filter((action) => action.enabled).map((action) => action.id),
    );
    expect([...configuredIds].every((id) => enabledIds.has(id))).toBe(true);
  });
});
