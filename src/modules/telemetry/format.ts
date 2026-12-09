export function compactNumber(value: number | null | undefined): string {
  if (value === null || value === undefined) return "—";
  return new Intl.NumberFormat(undefined, {
    notation: value >= 10_000 ? "compact" : "standard",
    maximumFractionDigits: 1,
  }).format(value);
}

export function contextUsage(
  inputTokens: number,
  contextWindow: number | null,
): string {
  if (!contextWindow) return `${compactNumber(inputTokens)} input`;
  const percent = Math.min(100, (inputTokens / contextWindow) * 100);
  return `${percent.toFixed(percent < 10 ? 1 : 0)}% context`;
}
