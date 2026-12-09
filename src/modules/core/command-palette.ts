export interface CommandPaletteItem {
  id: string;
  label: string;
  keywords: string[];
  category: string;
  disabledReason?: string | null;
  onActivate: () => void | Promise<void>;
}

export interface RankedCommandPaletteItem extends CommandPaletteItem {
  score: number;
}

function subsequenceScore(query: string, candidate: string): number | null {
  if (!query) return 0;
  let queryIndex = 0;
  let score = 0;
  let previousMatch = -2;
  for (
    let index = 0;
    index < candidate.length && queryIndex < query.length;
    index += 1
  ) {
    if (candidate[index] !== query[queryIndex]) continue;
    score += index === previousMatch + 1 ? 8 : 3;
    if (index === 0 || /[\s:/_-]/.test(candidate[index - 1] ?? "")) {
      score += 5;
    }
    previousMatch = index;
    queryIndex += 1;
  }
  return queryIndex === query.length ? score - candidate.length * 0.01 : null;
}

export function rankCommandPaletteItems(
  items: CommandPaletteItem[],
  query: string,
  recentIds: string[] = [],
): RankedCommandPaletteItem[] {
  const normalized = query.trim().toLowerCase();
  const queryTokens = normalized ? normalized.split(/\s+/) : [];
  return items
    .map((item) => {
      const fields = [item.label, item.category, ...item.keywords].map(
        (field) => field.toLowerCase(),
      );
      const tokenScores = queryTokens.map((token) => {
        const matches = fields
          .map((field) => subsequenceScore(token, field))
          .filter((score): score is number => score !== null);
        return matches.length ? Math.max(...matches) : null;
      });
      if (tokenScores.some((score) => score === null)) return null;
      const base = tokenScores.reduce<number>(
        (total, score) => total + (score ?? 0),
        0,
      );
      const recentIndex = recentIds.indexOf(item.id);
      return {
        ...item,
        score: base + (recentIndex < 0 ? 0 : Math.max(2, 10 - recentIndex)),
      };
    })
    .filter((item): item is RankedCommandPaletteItem => item !== null)
    .sort(
      (left, right) =>
        right.score - left.score || left.label.localeCompare(right.label),
    );
}
