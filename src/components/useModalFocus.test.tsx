// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useModalFocus } from "./useModalFocus";
afterEach(cleanup);
function Fixture({
  close,
  busy = false,
}: {
  close: () => void;
  busy?: boolean;
}) {
  const ref = useModalFocus(close, busy);
  return (
    <section ref={ref} role="dialog" tabIndex={-1}>
      <button>Cancel</button>
      <button disabled>Unavailable</button>
      <input aria-label="Confirmation" />
    </section>
  );
}
it("contains keyboard and programmatic focus and restores the launcher", () => {
  const launcher = document.createElement("button");
  document.body.appendChild(launcher);
  launcher.focus();
  const close = vi.fn();
  const view = render(<Fixture close={close} />);
  const first = screen.getByRole("button", { name: "Cancel" });
  const last = screen.getByLabelText("Confirmation");
  expect(document.activeElement).toBe(first);
  fireEvent.keyDown(first, { key: "Tab", shiftKey: true });
  expect(document.activeElement).toBe(last);
  fireEvent.keyDown(last, { key: "Tab" });
  expect(document.activeElement).toBe(first);
  launcher.focus();
  expect(document.activeElement).toBe(first);
  fireEvent.keyDown(first, { key: "Escape" });
  expect(close).toHaveBeenCalledOnce();
  view.unmount();
  expect(document.activeElement).toBe(launcher);
  launcher.remove();
});
it("retains the close guard during a destructive operation", () => {
  const close = vi.fn();
  const view = render(<Fixture close={close} busy />);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(close).not.toHaveBeenCalled();
  view.rerender(<Fixture close={close} />);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(close).toHaveBeenCalledOnce();
});
