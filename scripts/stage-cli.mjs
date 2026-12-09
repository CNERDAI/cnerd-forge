import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { cliBuildPlan, stageCliBinary } from "./cli-sidecar.mjs";

const root = process.cwd();
const release = process.argv.includes("--release");
const offline = process.argv.includes("--offline");
const test = process.argv.includes("--test");

function run(command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: root,
    stdio: "inherit",
    ...options,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`${command} failed (${result.status ?? result.signal}).`);
  }
  return result;
}

try {
  run(process.execPath, ["scripts/verify-version.mjs"]);
  const rustc = run("rustc", ["-vV"], {
    stdio: "pipe",
    encoding: "utf8",
  });
  const host = rustc.stdout.match(/^host: (.+)$/m)?.[1]?.trim();
  if (!host) throw new Error("Could not determine the Rust host target.");
  const plan = cliBuildPlan({ root, host, release, offline });
  if (test && plan.target !== host) {
    throw new Error("Native tests must run on their matching host target.");
  }
  const metadata = run("cargo", plan.metadataArgs, {
    stdio: "pipe",
    encoding: "utf8",
  });
  const targetDirectory = JSON.parse(metadata.stdout).target_directory;
  const source = path.join(
    targetDirectory,
    plan.target,
    release ? "release" : "debug",
    plan.executable,
  );
  const destination = path.join(root, "src-tauri", "binaries", plan.sidecar);
  const version = JSON.parse(fs.readFileSync("package.json", "utf8")).version;

  // Only CLI bootstrap omits external binaries. Normal app/test builds retain
  // the original configuration and consume the verified real CLI. No temporary
  // placeholder is created, even when the compilation fails.
  run("cargo", plan.buildArgs, { env: plan.bootstrapEnv });
  stageCliBinary({
    source,
    destination,
    target: plan.target,
    version,
    verifyVersion: plan.target === host,
  });
  console.log(`Staged verified CLI: ${path.relative(root, destination)}`);
  if (test) run("cargo", plan.testArgs);
} catch (error) {
  console.error(`CLI staging failed: ${error.message}`);
  process.exitCode = 1;
}
