import { confirm } from "@tauri-apps/plugin-dialog";

/**
 * Ask the user to confirm an action and resolve to their answer.
 *
 * In the packaged app `window.confirm` is replaced by the dialog plugin with an
 * async function, so `if (!window.confirm(…))` never blocks: the returned
 * Promise is always truthy. Always `await` this helper instead. Any failure to
 * show the dialog counts as "no".
 */
export async function confirmAction(message: string): Promise<boolean> {
  if (!("__TAURI_INTERNALS__" in window)) {
    // Browser preview and unit tests: the built-in dialog is synchronous.
    return window.confirm(message) === true;
  }
  try {
    return (
      (await confirm(message, { title: "CNerd Forge", kind: "warning" })) ===
      true
    );
  } catch {
    return false;
  }
}
