import type { KeyboardEvent, MouseEvent } from "react";

/**
 * Props for a link the webview must never follow itself. There is no `href`:
 * with one, the webview's native context menu ("Open Link", "Open link in
 * new window") could navigate or open an app-owned window without passing
 * through our handler. The URL is shown as a tooltip instead.
 */
export function nativeLinkProps(url: string, open: () => void) {
  return {
    role: "link" as const,
    tabIndex: 0,
    title: url,
    onClick: (event: MouseEvent<HTMLElement>) => {
      event.preventDefault();
      open();
    },
    onAuxClick: (event: MouseEvent<HTMLElement>) => {
      if (event.button !== 1) return;
      event.preventDefault();
      open();
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      if (event.key !== "Enter") return;
      event.preventDefault();
      open();
    },
  };
}
