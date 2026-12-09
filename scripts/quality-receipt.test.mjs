import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";
import {
  verifyReceipt,
  REQUIRED_CHECKS,
  sourceSetDigest,
} from "./verify-quality-receipt.mjs";
const hash = (s) => createHash("sha256").update(s).digest("hex");
test("quality receipt rejects stale identity, failures, self-review and missing human release acceptance", () => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "forge-receipt-"));
  try {
    fs.writeFileSync(
      path.join(root, "package.json"),
      JSON.stringify({ version: "1.0.0" }),
    );
    fs.writeFileSync(path.join(root, "source.txt"), "fixture");
    fs.writeFileSync(path.join(root, "check.txt"), "observed pass");
    const sourceFiles = { "source.txt": hash("fixture") };
    const sourceDigest = hash(
      JSON.stringify(Object.entries(sourceFiles).sort()),
    );
    const receipt = {
      policyVersion: "forge-quality/1",
      releaseVersion: "1.0.0",
      baseCommit: "a".repeat(40),
      sourceFiles,
      sourceDigest,
      implementer: "builder",
      review: {
        reviewer: "reviewer",
        disposition: "passed",
        blockingFindings: 0,
        sourceDigest,
      },
      checks: REQUIRED_CHECKS.map((id) => ({
        id,
        status: "passed",
        exitCode: 0,
        sourceDigest,
        log: "check.txt",
        logSha256: hash("observed pass"),
      })),
    };
    assert.deepEqual(verifyReceipt(receipt, root), []);
    const bindDeletions = (deletedFiles) => {
      const sourceDigest = sourceSetDigest(sourceFiles, deletedFiles);
      return {
        ...receipt,
        deletedFiles,
        sourceDigest,
        review: { ...receipt.review, sourceDigest },
        checks: receipt.checks.map((check) => ({ ...check, sourceDigest })),
      };
    };
    const deletion = bindDeletions(["removed.txt"]);
    assert.deepEqual(verifyReceipt(deletion, root), []);
    assert.match(
      verifyReceipt({ ...deletion, deletedFiles: [] }, root).join(),
      /Source set identity is stale/,
    );
    fs.writeFileSync(path.join(root, "removed.txt"), "unexpected content");
    assert.match(
      verifyReceipt(deletion, root).join(),
      /Deleted source path still exists/,
    );
    assert.match(
      verifyReceipt(bindDeletions(["../outside.txt"]), root).join(),
      /Unsafe evidence path/,
    );
    assert.match(
      verifyReceipt(bindDeletions(["linked\\missing.txt"]), root).join(),
      /Unsafe evidence path/,
    );
    fs.symlinkSync(
      root,
      path.join(root, "linked"),
      process.platform === "win32" ? "junction" : "dir",
    );
    assert.match(
      verifyReceipt(bindDeletions(["linked/missing.txt"]), root).join(),
      /must not traverse symlinks/,
    );
    assert.match(
      verifyReceipt(bindDeletions(["source.txt"]), root).join(),
      /also has source content/,
    );
    assert.match(
      verifyReceipt(receipt, root, { release: true }).join(),
      /Human release/,
    );
    assert.match(
      verifyReceipt(
        { ...receipt, review: { ...receipt.review, reviewer: "builder" } },
        root,
      ).join(),
      /Independent reviewer/,
    );
    assert.match(
      verifyReceipt({ ...receipt, checks: [] }, root).join(),
      /Required check/,
    );
    fs.writeFileSync(path.join(root, "source.txt"), "changed");
    assert.match(verifyReceipt(receipt, root).join(), /Stale source/);
  } finally {
    fs.rmSync(root, { recursive: true, force: true });
  }
});
