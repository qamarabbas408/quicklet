export function parseDimension(value: string): number | null {
  const trimmed = value.trim();
  if (trimmed === "") return null;
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed) || !Number.isInteger(parsed) || parsed < 1) {
    return null;
  }
  return parsed;
}

export function derivedHeight(
  sourceWidth: number,
  sourceHeight: number,
  width: number,
): number {
  return Math.max(1, Math.round((sourceHeight * width) / sourceWidth));
}

export function derivedWidth(
  sourceWidth: number,
  sourceHeight: number,
  height: number,
): number {
  return Math.max(1, Math.round((sourceWidth * height) / sourceHeight));
}

export function percentageDimensions(
  sourceWidth: number,
  sourceHeight: number,
  percent: number,
): { width: number; height: number } {
  return {
    width: Math.max(1, Math.round((sourceWidth * percent) / 100)),
    height: Math.max(1, Math.round((sourceHeight * percent) / 100)),
  };
}
