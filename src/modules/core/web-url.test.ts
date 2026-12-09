import { expect, it } from "vitest";
import { isWebUrl } from "./web-url";

it("accepts only absolute http and https URLs", () => {
  expect(isWebUrl("https://example.com/a")).toBe(true);
  expect(isWebUrl("http://example.com")).toBe(true);
  for (const href of [
    undefined,
    "",
    "file:///etc/passwd",
    "javascript:alert(1)",
    "data:text/html,hi",
    "cnerd://open-settings-about",
    "/relative",
    "example.com",
  ]) {
    expect(isWebUrl(href)).toBe(false);
  }
});
