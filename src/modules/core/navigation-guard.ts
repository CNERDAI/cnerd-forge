/**
 * A navigation guard answers whether the user may leave the current view.
 *
 * It answers synchronously when nothing is pending and returns a Promise when
 * it has to ask the user (the native confirm dialog is async in the packaged
 * app). Callers must treat a Promise as "not yet" and act only on `true`.
 */
export type GuardVerdict = boolean | Promise<boolean>;
export type NavigationGuard<T = never> = (next?: T) => GuardVerdict;

/** Resolve a verdict; a missing guard allows, a failing one refuses. */
export async function guardAllows(
  verdict: GuardVerdict | undefined,
): Promise<boolean> {
  if (verdict === undefined) return true;
  try {
    return (await verdict) === true;
  } catch {
    return false;
  }
}

/**
 * Run `proceed` once the guard allows it: immediately when the verdict is
 * synchronous, after the user's answer when it is a Promise, never on "no".
 */
export function whenGuardAllows(
  verdict: GuardVerdict | undefined,
  proceed: () => void,
): void {
  if (verdict === undefined || verdict === true) {
    proceed();
    return;
  }
  if (verdict === false) return;
  void guardAllows(verdict).then((allowed) => {
    if (allowed) proceed();
  });
}
