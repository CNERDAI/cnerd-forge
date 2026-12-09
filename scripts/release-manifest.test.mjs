import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { verifyCandidate } from "./release-candidate.mjs";
import { verifyCliVersionOutput } from "./cli-sidecar.mjs";
import { packageRunner } from "./package-runner.mjs";
import { digestFile, verifyManifest } from "./release-manifest.mjs";

test("staging and manifests accept the real CLI contract and reject stale or malformed versions", () => {
  assert.doesNotThrow(() =>
    verifyCliVersionOutput("cnerd 0.1.149 (local contract v1)\n", "0.1.149"),
  );
  for (const output of [
    "0.1.149",
    "cnerd 0.1.148 (local contract v1)",
    "cnerd 0.1.149 (local contract v2)",
    "unexpected cnerd 0.1.149 (local contract v1)",
  ])
    assert.throws(() => verifyCliVersionOutput(output, "0.1.149"));
});

test("Windows QA invokes the resolved package-manager JavaScript through Node without a shell", () => {
  const entry = "C:\\Tools With Spaces\\雪\\pnpm.cjs";
  const invocation = packageRunner(["build"], {
    platform: "win32",
    env: { npm_execpath: "C:\\pnpm.cmd" },
    resolve: () => entry,
  });
  assert.deepEqual(invocation, {
    executable: process.execPath,
    args: [entry, "build"],
  });
  assert.throws(
    () => packageRunner(["build"], { platform: "win32", env: {} }),
    /pnpm qa:native/,
  );
});

test("artifact verification rejects changed content, path traversal and unqualified evidence", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "cnerd-manifest-"));
  try {
    const name = "CNerd-Forge_1.2.3_darwin_aarch64.dmg";
    fs.writeFileSync(path.join(root, name), "fixture");
    const manifest = {
      schemaVersion: 1,
      sourceSha: "a".repeat(40),
      version: "1.2.3",
      productName: "CNerd Forge",
      qualification: "signed-platform-package",
      artifacts: [
        { name, bytes: 7, sha256: digestFile(path.join(root, name)) },
      ],
    };
    assert.equal(verifyManifest(manifest, root), manifest);
    assert.throws(() =>
      verifyManifest({ ...manifest, qualification: "unsigned" }, root),
    );
    assert.throws(() =>
      verifyManifest(
        {
          ...manifest,
          artifacts: [{ ...manifest.artifacts[0], name: `../${name}` }],
        },
        root,
      ),
    );
    fs.writeFileSync(path.join(root, name), "changed");
    assert.throws(() => verifyManifest(manifest, root), /Artifact changed/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});

test("candidate verification binds clean source, tag, version and exact HEAD", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "cnerd-candidate-"));
  const git = (...args) =>
    execFileSync("git", args, {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
  try {
    fs.mkdirSync(path.join(root, "src-tauri"));
    fs.mkdirSync(path.join(root, "scripts"));
    fs.writeFileSync(
      path.join(root, "package.json"),
      JSON.stringify({ version: "1.2.3", type: "module" }),
    );
    fs.writeFileSync(
      path.join(root, "src-tauri/tauri.conf.json"),
      JSON.stringify({
        version: "1.2.3",
        productName: "CNerd Forge",
        identifier: "com.cnerd.agentcenter",
      }),
    );
    fs.writeFileSync(
      path.join(root, "src-tauri/Cargo.toml"),
      '[package]\nversion = "1.2.3"\n',
    );
    fs.copyFileSync(
      "scripts/verify-version.mjs",
      path.join(root, "scripts/verify-version.mjs"),
    );
    git("init");
    git("config", "user.name", "Release Fixture");
    git("config", "user.email", "fixture@example.invalid");
    git("add", ".");
    git("commit", "-m", "Fixture candidate");
    git("tag", "v1.2.3");
    const sha = git("rev-parse", "HEAD");
    assert.equal(verifyCandidate(root, sha, "1.2.3").sourceSha, sha);
    assert.throws(
      () => verifyCandidate(root, "b".repeat(40), "1.2.3"),
      /HEAD changed/,
    );
    fs.writeFileSync(path.join(root, "unreviewed.txt"), "new source");
    assert.throws(() => verifyCandidate(root, sha, "1.2.3"), /dirty/);
    git("add", ".");
    git("commit", "-m", "Changed candidate");
    assert.throws(
      () => verifyCandidate(root, git("rev-parse", "HEAD"), "1.2.3"),
      /tag disagrees/,
    );
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
