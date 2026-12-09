import { useEffect, useRef } from "react";

const modalStack: HTMLElement[] = [];
const selector = "button, input, select, textarea, a[href], [tabindex]";

export function useModalFocus(onClose: () => void, busy: boolean, open = true) {
  const ref = useRef<HTMLElement>(null);
  const latest = useRef({ onClose, busy });
  useEffect(() => {
    latest.current = { onClose, busy };
  }, [onClose, busy]);
  useEffect(() => {
    const root = ref.current;
    if (!open || !root) return;
    const previous =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    modalStack.push(root);
    const focusable = () =>
      Array.from(root.querySelectorAll<HTMLElement>(selector)).filter(
        (item) =>
          item.tabIndex >= 0 &&
          !item.matches(":disabled") &&
          !item.closest("[hidden], [inert], [aria-hidden='true']") &&
          getComputedStyle(item).display !== "none" &&
          getComputedStyle(item).visibility !== "hidden",
      );
    const first = () => (focusable()[0] ?? root).focus();
    first();
    const isTop = () => modalStack[modalStack.length - 1] === root;
    const keyboard = (event: KeyboardEvent) => {
      if (!isTop()) return;
      if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        if (!latest.current.busy) latest.current.onClose();
      } else if (event.key === "Tab") {
        const items = focusable();
        const index = items.indexOf(document.activeElement as HTMLElement);
        if (!items.length) {
          event.preventDefault();
          root.focus();
        } else if (event.shiftKey && index <= 0) {
          event.preventDefault();
          items[items.length - 1].focus();
        } else if (
          !event.shiftKey &&
          (index === -1 || index === items.length - 1)
        ) {
          event.preventDefault();
          items[0].focus();
        }
      }
    };
    const contain = (event: FocusEvent) => {
      if (isTop() && !root.contains(event.target as Node)) first();
    };
    document.addEventListener("keydown", keyboard, true);
    document.addEventListener("focusin", contain);
    return () => {
      const wasTop = isTop();
      modalStack.splice(modalStack.indexOf(root), 1);
      document.removeEventListener("keydown", keyboard, true);
      document.removeEventListener("focusin", contain);
      if (wasTop && previous?.isConnected) previous.focus();
    };
  }, [open]);
  return ref;
}
