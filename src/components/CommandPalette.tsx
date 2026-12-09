import { profileStorage } from "../modules/core/profile-storage";
import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Search, X } from "lucide-react";
import {
  rankCommandPaletteItems,
  type CommandPaletteItem,
} from "../modules/core/command-palette";

export function CommandPalette({
  items,
  onClose,
}: {
  items: CommandPaletteItem[];
  onClose: () => void;
}) {
  const dialogRef = useRef<HTMLElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const [recentIds, setRecentIds] = useState<string[]>(() => {
    try {
      const stored: unknown = JSON.parse(
        profileStorage.getItem("cnerd:recent-commands") ?? "[]",
      );
      return Array.isArray(stored)
        ? stored
            .filter((value): value is string => typeof value === "string")
            .slice(0, 12)
        : [];
    } catch {
      return [];
    }
  });
  const ranked = useMemo(
    () => rankCommandPaletteItems(items, query, recentIds).slice(0, 50),
    [items, query, recentIds],
  );
  const resolvedActiveIndex = Math.min(
    activeIndex,
    Math.max(ranked.length - 1, 0),
  );
  const active = ranked[resolvedActiveIndex];

  useEffect(() => {
    previousFocusRef.current = document.activeElement as HTMLElement | null;
    const applicationRoot = document.getElementById("root");
    const wasInert = applicationRoot?.hasAttribute("inert") ?? false;
    const previousAriaHidden = applicationRoot?.getAttribute("aria-hidden");
    applicationRoot?.setAttribute("inert", "");
    applicationRoot?.setAttribute("aria-hidden", "true");
    inputRef.current?.focus();
    return () => {
      if (!wasInert) applicationRoot?.removeAttribute("inert");
      if (previousAriaHidden === null)
        applicationRoot?.removeAttribute("aria-hidden");
      else if (previousAriaHidden !== undefined)
        applicationRoot?.setAttribute("aria-hidden", previousAriaHidden);
      previousFocusRef.current?.focus();
    };
  }, []);

  useEffect(() => setActiveIndex(0), [query]);

  function activate(item: CommandPaletteItem | undefined) {
    if (!item || item.disabledReason) return;
    const nextRecent = [
      item.id,
      ...recentIds.filter((id) => id !== item.id),
    ].slice(0, 12);
    setRecentIds(nextRecent);
    try {
      profileStorage.setItem(
        "cnerd:recent-commands",
        JSON.stringify(nextRecent),
      );
    } catch {
      // Recent weighting is optional; command execution must remain available.
    }
    onClose();
    void item.onActivate();
  }

  function handleKeyDown(event: React.KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onClose();
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      setActiveIndex((index) =>
        ranked.length ? (index + 1) % ranked.length : 0,
      );
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      setActiveIndex((index) =>
        ranked.length ? (index - 1 + ranked.length) % ranked.length : 0,
      );
    } else if (event.key === "Enter") {
      event.preventDefault();
      activate(active);
    } else if (event.key === "Tab") {
      const focusable = Array.from(
        dialogRef.current?.querySelectorAll<HTMLElement>(
          'input, button:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ) ?? [],
      );
      if (focusable.length === 0) return;
      const current = focusable.indexOf(document.activeElement as HTMLElement);
      const next = event.shiftKey
        ? (current - 1 + focusable.length) % focusable.length
        : (current + 1) % focusable.length;
      event.preventDefault();
      focusable[next]?.focus();
    }
  }

  return createPortal(
    <div
      className="command-palette-backdrop"
      onMouseDown={(event) => event.target === event.currentTarget && onClose()}
    >
      <section
        ref={dialogRef}
        className="command-palette"
        role="dialog"
        aria-modal="true"
        aria-labelledby="command-palette-title"
        onKeyDown={handleKeyDown}
      >
        <header>
          <Search size={17} aria-hidden="true" />
          <label
            className="sr-only"
            htmlFor="command-palette-search"
            id="command-palette-title"
          >
            Search commands
          </label>
          <input
            ref={inputRef}
            id="command-palette-search"
            role="combobox"
            aria-controls="command-palette-results"
            aria-expanded="true"
            aria-autocomplete="list"
            aria-activedescendant={active ? `command-${active.id}` : undefined}
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            placeholder="Search commands, projects, sessions, and environments"
          />
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            aria-label="Close command palette"
          >
            <X size={16} />
          </button>
        </header>
        <p className="sr-only" role="status" aria-live="polite">
          {ranked.length} results
        </p>
        <div
          id="command-palette-results"
          className="command-palette-results"
          role="listbox"
          aria-label="Commands"
        >
          {ranked.map((item, index) => (
            <button
              id={`command-${item.id}`}
              key={item.id}
              type="button"
              role="option"
              aria-selected={index === resolvedActiveIndex}
              aria-disabled={Boolean(item.disabledReason)}
              className={index === resolvedActiveIndex ? "is-active" : ""}
              onMouseMove={() => setActiveIndex(index)}
              onClick={() => activate(item)}
            >
              <span>
                <strong>{item.label}</strong>
                <small>
                  {item.disabledReason ?? item.keywords[0] ?? "Ready"}
                </small>
              </span>
              <em>{item.category}</em>
            </button>
          ))}
          {ranked.length === 0 && (
            <p className="command-palette-empty">No matching commands.</p>
          )}
        </div>
        <footer>
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> navigate
          </span>
          <span>
            <kbd>Enter</kbd> open
          </span>
          <span>
            <kbd>Esc</kbd> close
          </span>
        </footer>
      </section>
    </div>,
    document.body,
  );
}
