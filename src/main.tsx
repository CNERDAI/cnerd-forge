import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { RootErrorBoundary } from "./components/RootErrorBoundary";
import { loadAppProfile } from "./modules/core/app-profile";

const root = ReactDOM.createRoot(
  document.getElementById("root") as HTMLElement,
);

// Resolve the native profile before components read any cached project/UI state.
void loadAppProfile()
  .then(() =>
    root.render(
      <React.StrictMode>
        <RootErrorBoundary>
          <App />
        </RootErrorBoundary>
      </React.StrictMode>,
    ),
  )
  .catch((error: unknown) =>
    root.render(
      <main role="alert" style={{ padding: 24 }}>
        <h1>Could not open your Forge profile</h1>
        <p>{String(error)}</p>
        <button type="button" onClick={() => window.location.reload()}>
          Try again
        </button>
      </main>,
    ),
  );
