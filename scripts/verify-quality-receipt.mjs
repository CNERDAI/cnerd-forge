import fs from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export const REQUIRED_CHECKS = [
  "version",
  "contract",
  "format",
  "lint",
  "frontend-tests",
  "node-tests",
  "native-tests",
  "native-ui",
  "build",
  "release-security",
];
const hash = (bytes) => createHash("sha256").update(bytes).digest("hex");
export function sourceSetDigest(source, deletedFiles = []) {
  const files = Object.entries(source).sort();
  return hash(
    JSON.stringify(
      deletedFiles.length
        ? { files, deletedFiles: [...deletedFiles].sort() }
        : files,
    ),
  );
}
export function verifyReceipt(receipt, root, { release = false } = {}) {
  const failures = [];
  const expect = (condition, reason) => {
    if (!condition) failures.push(reason);
  };
  const safeParts = (name) => {
    if (
      typeof name !== "string" ||
      path.isAbsolute(name) ||
      name.includes("\\") ||
      name.split(/[\\/]/).some((part) => !part || part === "." || part === "..")
    )
      throw Error("Unsafe evidence path");
    return name.split("/");
  };
  const safeFile = (name) => {
    let cursor = root;
    for (const part of safeParts(name)) {
      cursor = path.join(cursor, part);
      if (fs.lstatSync(cursor).isSymbolicLink())
        throw Error("Evidence must not traverse symlinks");
    }
    return fs.readFileSync(cursor);
  };
  expect(
    receipt.policyVersion === "forge-quality/1",
    "Quality policy version is missing or unsupported",
  );
  expect(
    receipt.releaseVersion ===
      JSON.parse(fs.readFileSync(path.join(root, "package.json"))).version,
    "Receipt release version does not match source",
  );
  expect(
    /^[0-9a-f]{40}$/.test(receipt.baseCommit ?? ""),
    "Receipt needs its Git base identity",
  );
  const source = receipt.sourceFiles ?? {};
  const deletedFiles = Array.isArray(receipt.deletedFiles)
    ? receipt.deletedFiles
    : [];
  expect(
    receipt.deletedFiles === undefined || Array.isArray(receipt.deletedFiles),
    "Deleted source paths must be an array",
  );
  expect(
    new Set(deletedFiles).size === deletedFiles.length,
    "Deleted source paths must be unique",
  );
  expect(Object.keys(source).length > 0, "Receipt has no source identities");
  for (const [name, digest] of Object.entries(source)) {
    try {
      expect(hash(safeFile(name)) === digest, `Stale source identity: ${name}`);
    } catch (error) {
      failures.push(`${name}: ${error.message}`);
    }
  }
  for (const name of deletedFiles) {
    try {
      expect(
        !(name in source),
        `Deleted path also has source content: ${name}`,
      );
      let cursor = root;
      let absent = false;
      for (const part of safeParts(name)) {
        cursor = path.join(cursor, part);
        try {
          if (fs.lstatSync(cursor).isSymbolicLink())
            throw Error("Deleted path must not traverse symlinks");
        } catch (error) {
          if (error.code !== "ENOENT") throw error;
          absent = true;
          break;
        }
      }
      expect(absent, `Deleted source path still exists: ${name}`);
    } catch (error) {
      failures.push(`${name}: ${error.message}`);
    }
  }
  expect(
    receipt.sourceDigest === sourceSetDigest(source, deletedFiles),
    "Source set identity is stale",
  );
  for (const id of REQUIRED_CHECKS) {
    const check = receipt.checks?.find((item) => item.id === id);
    expect(
      check?.status === "passed" && check?.exitCode === 0,
      `Required check has not passed: ${id}`,
    );
    expect(
      check?.sourceDigest === receipt.sourceDigest,
      `Check is not bound to this source: ${id}`,
    );
    if (check?.log && check?.logSha256) {
      try {
        expect(
          hash(safeFile(check.log)) === check.logSha256,
          `Changed evidence log: ${id}`,
        );
      } catch (error) {
        failures.push(`${id}: ${error.message}`);
      }
    } else expect(false, `Missing evidence log: ${id}`);
  }
  expect(
    Boolean(
      receipt.implementer &&
      receipt.review?.reviewer &&
      receipt.implementer !== receipt.review.reviewer,
    ),
    "Independent reviewer identity is required",
  );
  expect(
    receipt.review?.disposition === "passed" &&
      receipt.review?.blockingFindings === 0 &&
      receipt.review?.sourceDigest === receipt.sourceDigest,
    "Independent review is missing, stale, or blocking",
  );
  if (release)
    expect(
      receipt.humanAcceptance?.accepted === true &&
        Boolean(receipt.humanAcceptance?.actor) &&
        receipt.humanAcceptance?.sourceDigest === receipt.sourceDigest,
      "Human release acceptance is pending",
    );
  return failures;
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const root = process.cwd();
  const receipt = JSON.parse(
    fs.readFileSync(path.join(root, "docs/quality/receipt.json")),
  );
  const errors = verifyReceipt(receipt, root, {
    release: process.argv.includes("--release"),
  });
  const comparisonBase = process.env.FORGE_QUALITY_BASE || receipt.baseCommit;
  if (comparisonBase) {
    const changed = execFileSync(
      "git",
      ["diff", "--name-only", comparisonBase, "--"],
      { encoding: "utf8" },
    )
      .trim()
      .split("\n")
      .filter(Boolean);
    const untracked = execFileSync(
      "git",
      ["ls-files", "--others", "--exclude-standard"],
      { encoding: "utf8" },
    )
      .trim()
      .split("\n")
      .filter(Boolean);
    for (const name of new Set([...changed, ...untracked])) {
      if (
        name === "docs/quality/receipt.json" ||
        name.startsWith("docs/quality/evidence/")
      )
        continue;
      if (
        !(name in receipt.sourceFiles) &&
        !receipt.deletedFiles?.includes(name)
      )
        errors.push(`Changed file is absent from the receipt: ${name}`);
    }
  }
  if (errors.length) {
    process.stderr.write(
      errors.map((error) => `Quality gate: ${error}`).join("\n") + "\n",
    );
    process.exitCode = 1;
  } else
    process.stdout.write(
      "Source identity, required checks and independent review are current. This does not authorize publication or installation.\n",
    );
}
