import { describe, expect, it } from "vitest";
import { actions } from "./actions";

describe("radial action categories", () => {
  it("labels the compress category as Archive", () => {
    expect(actions.find((action) => action.id === "compress")?.label).toBe(
      "Archive",
    );
  });
});
