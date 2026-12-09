// @vitest-environment jsdom

import { useState } from "react";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  rankCommandPaletteItems,
  type CommandPaletteItem,
} from "../modules/core/command-palette";
import { CommandPalette } from "./CommandPalette";

const items = (activate = vi.fn()): CommandPaletteItem[] => [
  {
    id: "navigation.settings",
    label: "Open Settings",
    keywords: ["preferences"],
    category: "Navigation",
    onActivate: activate,
  },
  {
    id: "environment.archived",
    label: "Environment: Archived branch",
    keywords: ["worktree"],
    category: "Environment",
    disabledReason: "Environment is archived.",
    onActivate: activate,
  },
  {
    id: "session.start",
    label: "Start Session",
    keywords: ["agent run"],
    category: "Session",
    onActivate: activate,
  },
];

afterEach(() => {
  cleanup();
  window.localStorage.clear();
});

describe("CommandPalette", () => {
  it("ranks deterministic subsequence matches and applies recent weighting", () => {
    const ranked = rankCommandPaletteItems(items(), "strt ssn");
    expect(ranked.map((item) => item.id)).toEqual(["session.start"]);

    const recent = rankCommandPaletteItems(items(), "", ["session.start"]);
    expect(recent[0].id).toBe("session.start");
  });

  it("does not create false matches by spanning unrelated semantic fields", () => {
    const environment: CommandPaletteItem = {
      id: "environment.primary",
      label: "Environment: Primary checkout",
      keywords: ["/private/tmp/cnerd-collaboration-smoke.Se1zOs"],
      category: "Environment",
      onActivate: vi.fn(),
    };
    expect(rankCommandPaletteItems([environment], "compact")).toEqual([]);
  });

  it("announces results, keeps disabled commands visible, and skips activation", () => {
    const activate = vi.fn();
    render(<CommandPalette items={items(activate)} onClose={vi.fn()} />);
    const search = screen.getByRole("combobox", { name: "Search commands" });
    fireEvent.change(search, { target: { value: "archived" } });
    expect(screen.getByRole("status").textContent).toBe("1 results");
    const archived = screen.getByRole("option", {
      name: /Environment: Archived branch/,
    });
    expect(archived.getAttribute("aria-disabled")).toBe("true");
    fireEvent.keyDown(search, { key: "Enter" });
    expect(activate).not.toHaveBeenCalled();
  });

  it("ignores malformed recent-command storage", () => {
    window.localStorage.setItem("cnerd:recent-commands", '{"not":"a list"}');
    expect(() =>
      render(<CommandPalette items={items()} onClose={vi.fn()} />),
    ).not.toThrow();
    expect(
      screen.getByRole("combobox", { name: "Search commands" }),
    ).toBeTruthy();
  });

  it("supports arrow navigation, activates Enter, and restores prior focus", () => {
    const activate = vi.fn();

    function Harness() {
      const [open, setOpen] = useState(true);
      return (
        <>
          <button type="button" autoFocus>
            Previous control
          </button>
          {open && (
            <CommandPalette
              items={items(activate)}
              onClose={() => setOpen(false)}
            />
          )}
        </>
      );
    }

    render(<Harness />);
    const search = screen.getByRole("combobox", { name: "Search commands" });
    expect(document.activeElement).toBe(search);
    fireEvent.keyDown(search, { key: "ArrowDown" });
    fireEvent.keyDown(search, { key: "Enter" });
    expect(activate).toHaveBeenCalledOnce();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Previous control" }),
    );
  });
});
