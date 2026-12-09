import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  cliBuildPlan,
  stageCliBinary,
  verifyCliBinary,
} from "./cli-sidecar.mjs";

const host = "aarch64-apple-darwin";

test("bootstrap is locked, target-explicit, and omits external binaries only in the child environment", () => {
  const config = {
    bundle: { externalBin: ["binaries/cnerd"], active: true },
    app: { security: { csp: "example" } },
  };
  const env = {
    TAURI_CONFIG: JSON.stringify(config),
    CARGO_TARGET_DIR: "custom target",
  };
  const plan = cliBuildPlan({
    root: "/repo",
    host,
    env,
    release: true,
    offline: true,
  });
  for (const args of [plan.metadataArgs, plan.buildArgs, plan.testArgs])
    assert.ok(args.includes("--locked"));
  assert.ok(plan.buildArgs.includes("--release"));
  assert.ok(plan.buildArgs.includes("--offline"));
  assert.deepEqual(plan.buildArgs.slice(-3), ["--target", host, "--release"]);
  assert.deepEqual(JSON.parse(plan.bootstrapEnv.TAURI_CONFIG), {
    ...config,
    bundle: { ...config.bundle, externalBin: [] },
  });
  assert.equal(env.TAURI_CONFIG, JSON.stringify(config));
  assert.equal(plan.bootstrapEnv.CARGO_TARGET_DIR, "custom target");
  assert.equal(plan.sidecar, `cnerd-${host}`);
});

test("selects target-specific executable names and rejects invalid target/config inputs", () => {
  const windows = "x86_64-pc-windows-msvc";
  const plan = cliBuildPlan({
    root: "/repo",
    host,
    env: { CNERD_BUILD_TARGET: windows },
  });
  assert.equal(plan.executable, "cnerd.exe");
  assert.equal(plan.sidecar, `cnerd-${windows}.exe`);
  assert.equal(
    cliBuildPlan({ root: "/repo", host, env: { CARGO_BUILD_TARGET: windows } })
      .target,
    windows,
  );
  assert.throws(
    () =>
      cliBuildPlan({
        root: "/repo",
        host,
        env: { CNERD_BUILD_TARGET: "../target" },
      }),
    /target triple/,
  );
  assert.throws(
    () => cliBuildPlan({ root: "/repo", host, env: { TAURI_CONFIG: "[]" } }),
    /object/,
  );
});

function fixture(t) {
  const root = fs.mkdtempSync(
    path.join(os.tmpdir(), "cnerd-cli-staging-test-"),
  );
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, "compiled");
  const destination = path.join(root, "binaries", "cnerd");
  fs.mkdirSync(path.dirname(destination));
  fs.writeFileSync(destination, "existing verified artifact");
  return { root, source, destination };
}

test("rejects tiny and padded placeholders without replacing a prior staged artifact", (t) => {
  const f = fixture(t);
  for (const bytes of [
    Buffer.from("#!/bin/sh\nexit 1\n"),
    Buffer.alloc(2048, "x"),
  ]) {
    fs.writeFileSync(f.source, bytes);
    assert.throws(
      () => stageCliBinary({ ...f, target: host, version: "0.1.137" }),
      /placeholder|native binary/,
    );
    assert.equal(
      fs.readFileSync(f.destination, "utf8"),
      "existing verified artifact",
    );
    assert.deepEqual(fs.readdirSync(path.dirname(f.destination)), ["cnerd"]);
  }
});

test("rejects a stale version without replacing a prior staged artifact", (t) => {
  const f = fixture(t);
  const bytes = Buffer.alloc(2048);
  Buffer.from("cffaedfe", "hex").copy(bytes);
  fs.writeFileSync(f.source, bytes);
  assert.throws(
    () =>
      stageCliBinary({
        ...f,
        target: host,
        version: "0.1.137",
        verifyVersion: true,
        versionCommand: () => ({
          status: 0,
          stdout: "cnerd 0.1.136 (local contract v1)",
        }),
      }),
    /declared release version/,
  );
  assert.equal(
    fs.readFileSync(f.destination, "utf8"),
    "existing verified artifact",
  );
});

test("stages byte-identical native output only after successful version verification", (t) => {
  const f = fixture(t);
  const bytes = Buffer.alloc(2048);
  Buffer.from("cffaedfe", "hex").copy(bytes);
  fs.writeFileSync(f.source, bytes);
  stageCliBinary({
    ...f,
    target: host,
    version: "0.1.137",
    verifyVersion: true,
    versionCommand: () => ({
      status: 0,
      stdout: "cnerd 0.1.137 (local contract v1)\n",
    }),
  });
  assert.deepEqual(fs.readFileSync(f.destination), bytes);
  assert.deepEqual(fs.readdirSync(path.dirname(f.destination)), ["cnerd"]);
});

test("recognizes platform binary headers and rejects a wrong format", (t) => {
  const f = fixture(t);
  for (const [target, header] of [
    [host, "cffaedfe"],
    ["x86_64-pc-windows-msvc", "4d5a0000"],
    ["x86_64-unknown-linux-gnu", "7f454c46"],
  ]) {
    const bytes = Buffer.alloc(2048);
    Buffer.from(header, "hex").copy(bytes);
    fs.writeFileSync(f.source, bytes);
    verifyCliBinary(f.source, target);
    assert.throws(
      () =>
        verifyCliBinary(
          f.source,
          target.includes("windows") ? host : "x86_64-pc-windows-msvc",
        ),
      /native binary/,
    );
  }
});
