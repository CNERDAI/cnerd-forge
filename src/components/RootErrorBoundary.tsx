import { Component, type ErrorInfo, type ReactNode } from "react";

type State = { error: unknown };

/**
 * Last-resort boundary: a render error shows what failed and a Reload button
 * instead of leaving a blank window.
 */
export class RootErrorBoundary extends Component<
  { children: ReactNode },
  State
> {
  state: State = { error: null };

  static getDerivedStateFromError(error: unknown): State {
    return { error: error ?? new Error("Unknown error") };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error("CNerd Forge stopped rendering", error, info.componentStack);
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    const message =
      error instanceof Error ? error.message || error.name : String(error);
    return (
      <main role="alert" style={{ padding: 24 }}>
        <h1>CNerd Forge hit an unexpected error</h1>
        <p>Your saved work is kept. Reload the window to continue.</p>
        <pre style={{ whiteSpace: "pre-wrap" }}>{message}</pre>
        <button type="button" onClick={() => window.location.reload()}>
          Reload
        </button>
      </main>
    );
  }
}
