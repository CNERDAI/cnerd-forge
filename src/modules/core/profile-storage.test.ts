// @vitest-environment jsdom
import { afterEach, expect, it } from "vitest";
import { profileStorage, setStorageProfile } from "./profile-storage";
afterEach(() => {
  setStorageProfile("normal");
  window.localStorage.clear();
});
it("preserves legacy Normal state while Test and QA have independent preferences", () => {
  window.localStorage.setItem(
    "cnerd:sidebar-expanded-projects",
    '["normal-project"]',
  );
  setStorageProfile("normal");
  expect(profileStorage.getItem("cnerd:sidebar-expanded-projects")).toBe(
    '["normal-project"]',
  );
  setStorageProfile("test");
  expect(profileStorage.getItem("cnerd:sidebar-expanded-projects")).toBeNull();
  profileStorage.setItem("cnerd:sidebar-expanded-projects", '["test-project"]');
  setStorageProfile("qa");
  expect(profileStorage.getItem("cnerd:sidebar-expanded-projects")).toBeNull();
  setStorageProfile("test");
  expect(profileStorage.getItem("cnerd:sidebar-expanded-projects")).toBe(
    '["test-project"]',
  );
  setStorageProfile("normal");
  expect(profileStorage.getItem("cnerd:sidebar-expanded-projects")).toBe(
    '["normal-project"]',
  );
});
