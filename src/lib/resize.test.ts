import { describe, expect, it } from "vitest";
import {
  derivedHeight,
  derivedWidth,
  parseDimension,
  percentageDimensions,
} from "./resize";

describe("resize dimension helpers", () => {
  it("derives dimensions from the effective source aspect ratio", () => {
    expect(derivedHeight(4000, 3000, 2000)).toBe(1500);
    expect(derivedWidth(4000, 3000, 1500)).toBe(2000);
    expect(derivedHeight(3, 1, 1)).toBe(1);
  });

  it("computes percentage presets with half-up rounding and a one-pixel floor", () => {
    expect(percentageDimensions(4000, 3000, 25)).toEqual({
      width: 1000,
      height: 750,
    });
    expect(percentageDimensions(4000, 3000, 50)).toEqual({
      width: 2000,
      height: 1500,
    });
    expect(percentageDimensions(4000, 3000, 75)).toEqual({
      width: 3000,
      height: 2250,
    });
    expect(percentageDimensions(3, 1, 25)).toEqual({ width: 1, height: 1 });
  });

  it("parses positive integer dimension fields", () => {
    expect(parseDimension(" 640 ")).toBe(640);
    expect(parseDimension("")).toBeNull();
    expect(parseDimension("0")).toBeNull();
    expect(parseDimension("-1")).toBeNull();
    expect(parseDimension("1.5")).toBeNull();
    expect(parseDimension("abc")).toBeNull();
  });
});
