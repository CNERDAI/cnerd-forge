export function formatUsdMicros(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) {
    return "—";
  }
  const absolute = Math.abs(value);
  if (absolute === 0) return "$0.00";
  if (absolute < 10_000) return "<$0.01";
  return new Intl.NumberFormat(undefined, {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: absolute < 1_000_000 ? 3 : 2,
  }).format(absolute / 1_000_000);
}

export function savingsLabel(value: number | null | undefined): string {
  return value !== null && value !== undefined && value < 0
    ? "Estimated premium"
    : "Estimated savings";
}

export function shortTier(value: string): string {
  if (value === "economy") return "Fast";
  return value.charAt(0).toUpperCase() + value.slice(1);
}
