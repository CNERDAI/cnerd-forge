import type { ReactNode } from "react";
import { backend } from "../modules/persistence/backend";
import { isWebUrl } from "../modules/core/web-url";
import { nativeLinkProps } from "./native-link";

/**
 * A link from AI-generated or research content. The webview must not follow
 * it itself (macOS ignores target=_blank; Windows may open an app-owned
 * window), so every activation goes to the native http(s)-only opener.
 */
export function ExternalWebLink({
  href,
  title,
  children,
}: {
  href: string;
  title?: string;
  children: ReactNode;
}) {
  function open() {
    if (!isWebUrl(href)) return;
    void backend.openWebUrl(href).catch((error: unknown) => {
      console.warn("Could not open link in the default browser", error);
    });
  }
  return (
    <a {...nativeLinkProps(href, open)} title={title ?? href}>
      {children}
    </a>
  );
}
