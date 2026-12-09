// @vitest-environment jsdom

import { afterEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";

const openWebUrl = vi.hoisted(() => vi.fn());

vi.mock("../modules/persistence/backend", () => ({
  backend: { openWebUrl },
}));

import { ExternalWebLink } from "./ExternalWebLink";

afterEach(() => {
  cleanup();
  openWebUrl.mockReset();
});

it("has no href for the webview to follow and opens through the native opener", () => {
  openWebUrl.mockResolvedValue(undefined);
  render(
    <ExternalWebLink href="https://example.org/source">Source</ExternalWebLink>,
  );
  const link = screen.getByRole("link", { name: "Source" });
  expect(link.hasAttribute("href")).toBe(false);
  expect(link.getAttribute("title")).toBe("https://example.org/source");
  expect(link.tabIndex).toBe(0);

  fireEvent.click(link);
  fireEvent.keyDown(link, { key: "Enter" });
  fireEvent(link, new MouseEvent("auxclick", { bubbles: true, button: 1 }));
  fireEvent.keyDown(link, { key: "a" });
  expect(openWebUrl).toHaveBeenCalledTimes(3);
  expect(openWebUrl).toHaveBeenCalledWith("https://example.org/source");
});

it("never opens a non-web URL", () => {
  render(<ExternalWebLink href="file:///etc/passwd">Local</ExternalWebLink>);
  fireEvent.click(screen.getByRole("link", { name: "Local" }));
  expect(openWebUrl).not.toHaveBeenCalled();
});
