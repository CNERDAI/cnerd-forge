import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

const projectRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const packageMetadata = JSON.parse(
  readFileSync(resolve(projectRoot, "package.json"), "utf8"),
);
const tauriConfig = JSON.parse(
  readFileSync(resolve(projectRoot, "src-tauri/tauri.conf.json"), "utf8"),
);
const cargoManifest = readFileSync(
  resolve(projectRoot, "src-tauri/Cargo.toml"),
  "utf8",
);
const cargoVersion = cargoManifest.match(
  /\[package\][\s\S]*?\nversion\s*=\s*"([^"]+)"/,
)?.[1];
const version = packageMetadata.version;
const expectedProductName = "CNerd Forge";

const mismatches = [
  cargoVersion !== version &&
    `src-tauri/Cargo.toml is ${cargoVersion ?? "missing"}`,
  tauriConfig.version !== version &&
    `src-tauri/tauri.conf.json is ${tauriConfig.version ?? "missing"}`,
  tauriConfig.productName !== expectedProductName &&
    `Tauri productName must be "${expectedProductName}"`,
].filter(Boolean);

if (mismatches.length > 0) {
  throw new Error(
    `Release version mismatch for package.json v${version}:\n- ${mismatches.join("\n- ")}`,
  );
}

console.log(`Release version: v${version}`);
