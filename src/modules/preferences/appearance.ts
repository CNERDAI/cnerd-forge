import { profileStorage } from "../core/profile-storage";
import type { AppearancePreferences } from "../core/types";

const STORAGE_KEY = "cnerd:appearance-preferences";

export const DEFAULT_APPEARANCE_PREFERENCES: AppearancePreferences = {
  repositoryStatusDensity: "detailed",
  showRepositoryLineTotals: true,
  showSidebarRepositoryStatus: true,
};

export function loadAppearancePreferences(): AppearancePreferences {
  try {
    const stored = JSON.parse(
      profileStorage.getItem(STORAGE_KEY) ?? "{}",
    ) as Partial<AppearancePreferences>;
    return {
      repositoryStatusDensity:
        stored.repositoryStatusDensity === "compact" ||
        stored.repositoryStatusDensity === "hidden"
          ? stored.repositoryStatusDensity
          : "detailed",
      showRepositoryLineTotals:
        typeof stored.showRepositoryLineTotals === "boolean"
          ? stored.showRepositoryLineTotals
          : true,
      showSidebarRepositoryStatus:
        typeof stored.showSidebarRepositoryStatus === "boolean"
          ? stored.showSidebarRepositoryStatus
          : true,
    };
  } catch {
    return { ...DEFAULT_APPEARANCE_PREFERENCES };
  }
}

export function saveAppearancePreferences(preferences: AppearancePreferences) {
  profileStorage.setItem(STORAGE_KEY, JSON.stringify(preferences));
}
