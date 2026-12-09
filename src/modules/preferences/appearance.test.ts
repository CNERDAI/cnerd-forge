// @vitest-environment jsdom

import { afterEach, expect, it } from "vitest";
import {
  DEFAULT_APPEARANCE_PREFERENCES,
  loadAppearancePreferences,
  saveAppearancePreferences,
} from "./appearance";

afterEach(() => window.localStorage.clear());

it("persists repository display preferences across launches", () => {
  const preferences = {
    repositoryStatusDensity: "compact" as const,
    showRepositoryLineTotals: false,
    showSidebarRepositoryStatus: false,
  };
  saveAppearancePreferences(preferences);
  expect(loadAppearancePreferences()).toEqual(preferences);
});

it("uses clear detailed repository status by default", () => {
  window.localStorage.setItem("cnerd:appearance-preferences", "not json");
  expect(loadAppearancePreferences()).toEqual(DEFAULT_APPEARANCE_PREFERENCES);
});
