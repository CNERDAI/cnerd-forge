import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import fs from "node:fs";
import path from "node:path";

export function cliBuildPlan({
  root,
  host,
  release = false,
  offline = false,
  env = process.env,
}) {
  const target =
    env.CNERD_BUILD_TARGET?.trim() || env.CARGO_BUILD_TARGET?.trim() || host;
  if (!/^[A-Za-z0-9._-]+$/.test(target)) {
    throw new Error("CNERD_BUILD_TARGET must be a Rust target triple.");
  }
  const config = JSON.parse(env.TAURI_CONFIG || "{}");
  if (!config || typeof config !== "object" || Array.isArray(config)) {
    throw new Error("TAURI_CONFIG must be an object.");
  }
  const bootstrapEnv = {
    ...env,
    TAURI_CONFIG: JSON.stringify({
      ...config,
      bundle: { ...config.bundle, externalBin: [] },
    }),
  };
  const common = ["--locked", "--manifest-path", "src-tauri/Cargo.toml"];
  if (offline) common.push("--offline");
  const targetArgs = ["--target", target];
  const profileArgs = release ? ["--release"] : [];
  const suffix = target.includes("windows") ? ".exe" : "";
  return {
    root,
    target,
    executable: `cnerd${suffix}`,
    sidecar: `cnerd-${target}${suffix}`,
    bootstrapEnv,
    metadataArgs: ["metadata", "--format-version", "1", "--no-deps", ...common],
    buildArgs: [
      "build",
      ...common,
      "--bin",
      "cnerd",
      ...targetArgs,
      ...profileArgs,
    ],
    testArgs: ["test", ...common, ...targetArgs, ...profileArgs],
  };
}

function fileDigest(filename) {
  const hash = createHash("sha256");
  const buffer = Buffer.alloc(64 * 1024);
  const descriptor = fs.openSync(filename, "r");
  try {
    let read;
    while ((read = fs.readSync(descriptor, buffer)) !== 0)
      hash.update(buffer.subarray(0, read));
    return hash.digest("hex");
  } finally {
    fs.closeSync(descriptor);
  }
}

export function verifyCliBinary(filename, target) {
  const stat = fs.statSync(filename);
  if (!stat.isFile() || stat.size < 1024) {
    throw new Error("The CLI artifact is missing or is a staging placeholder.");
  }
  const header = Buffer.alloc(4);
  const descriptor = fs.openSync(filename, "r");
  try {
    fs.readSync(descriptor, header, 0, header.length, 0);
  } finally {
    fs.closeSync(descriptor);
  }
  const valid = target.includes("windows")
    ? header.subarray(0, 2).equals(Buffer.from("MZ"))
    : target.includes("apple")
      ? ["cffaedfe", "feedfacf", "cafebabe", "bebafeca"].includes(
          header.toString("hex"),
        )
      : header.equals(Buffer.from([0x7f, 0x45, 0x4c, 0x46]));
  if (!valid)
    throw new Error(`The CLI artifact is not a native binary for ${target}.`);
}

export function verifyCliVersionOutput(output, version) {
  if (output?.trim() !== `cnerd ${version} (local contract v1)`) {
    throw new Error(
      "The CLI artifact did not report the declared release version.",
    );
  }
}

export function stageCliBinary({
  source,
  destination,
  target,
  version,
  verifyVersion = false,
  versionCommand = (filename) =>
    spawnSync(filename, ["--version"], { encoding: "utf8" }),
}) {
  verifyCliBinary(source, target);
  if (verifyVersion) {
    const result = versionCommand(source);
    if (result.error || result.status !== 0) {
      throw new Error(
        "The CLI artifact did not report the declared release version.",
      );
    }
    verifyCliVersionOutput(result.stdout, version);
  }
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  const temporary = `${destination}.${randomUUID()}.new`;
  try {
    fs.copyFileSync(source, temporary, fs.constants.COPYFILE_EXCL);
    if (!target.includes("windows")) fs.chmodSync(temporary, 0o755);
    verifyCliBinary(temporary, target);
    if (fileDigest(source) !== fileDigest(temporary)) {
      throw new Error("The staged CLI did not match the compiled artifact.");
    }
    fs.renameSync(temporary, destination);
  } finally {
    fs.rmSync(temporary, { force: true });
  }
}
