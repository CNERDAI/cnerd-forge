import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      "**/*.sync-conflict-*",
      // Retained release previews/evidence are not application source.
      "artifacts/**",
      "docs/public-preview/**",
      "docs/quality/*/**",
      "dist/**",
      "src-tauri/gen/**",
      "src-tauri/target/**",
      "src/modules/codex-adapter/generated/**",
    ],
  },
  {
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    files: ["**/*.{ts,tsx}"],
    languageOptions: {
      ecmaVersion: 2022,
      globals: globals.browser,
    },
    plugins: {
      "react-hooks": reactHooks,
      "react-refresh": reactRefresh,
    },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "warn",
      "react-refresh/only-export-components": [
        "warn",
        { allowConstantExport: true },
      ],
    },
  },
  {
    // The packaged app replaces window.confirm with an async dialog, so a
    // synchronous check never blocks. Use confirmAction() from confirm.ts.
    files: ["src/**/*.{ts,tsx}"],
    ignores: ["src/modules/core/confirm.ts", "src/**/*.test.{ts,tsx}"],
    rules: {
      "no-restricted-properties": [
        "error",
        {
          object: "window",
          property: "confirm",
          message: "Use `await confirmAction(...)` from modules/core/confirm.",
        },
        {
          object: "globalThis",
          property: "confirm",
          message: "Use `await confirmAction(...)` from modules/core/confirm.",
        },
      ],
      "no-restricted-globals": [
        "error",
        {
          name: "confirm",
          message: "Use `await confirmAction(...)` from modules/core/confirm.",
        },
      ],
    },
  },
);
