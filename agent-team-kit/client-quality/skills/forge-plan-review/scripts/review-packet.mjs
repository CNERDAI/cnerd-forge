#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";

export const PROFILES = Object.freeze({
  audience: [
    "cold-scroller",
    "first-time-visitor",
    "evidence-skeptic",
    "buyer-reviewer",
  ],
  delivery: ["first-time-visitor", "evidence-skeptic", "delivery-readiness"],
});
const digest = (value) => createHash("sha256").update(value).digest("hex");
const demand = (ok, message) => {
  if (!ok) throw new Error(message);
};

function localPath(target, workspace) {
  const root = fs.realpathSync(workspace);
  const resolved = path.resolve(root, target);
  const relative = path.relative(root, resolved);
  demand(
    relative &&
      !relative.startsWith(`..${path.sep}`) &&
      relative !== ".." &&
      !path.isAbsolute(relative),
    "Output/run must be inside the selected workspace",
  );
  let cursor = root;
  for (const part of relative.split(path.sep)) {
    cursor = path.join(cursor, part);
    if (fs.existsSync(cursor))
      demand(
        !fs.lstatSync(cursor).isSymbolicLink(),
        "Symlink paths are not allowed",
      );
    else {
      // lstat also detects dangling symlinks, which existsSync deliberately ignores.
      try {
        demand(
          !fs.lstatSync(cursor).isSymbolicLink(),
          "Symlink paths are not allowed",
        );
      } catch (error) {
        if (error.code !== "ENOENT") throw error;
      }
    }
  }
  return resolved;
}

function readSmall(file) {
  const stat = fs.lstatSync(file);
  demand(stat.isFile() && !stat.isSymbolicLink(), "Expected a regular file");
  demand(stat.size <= 65536, "File exceeds the 64 KiB review limit");
  return fs.readFileSync(file, "utf8");
}

export function prepare(
  input,
  output,
  clientId,
  profile,
  workspace = process.cwd(),
) {
  demand(
    /^[a-z0-9][a-z0-9-]{0,63}$/.test(clientId),
    "Client ID must be a lowercase slug",
  );
  demand(
    Object.hasOwn(PROFILES, profile),
    "Choose audience or delivery profile",
  );
  const source = readSmall(path.resolve(workspace, input));
  demand(source.trim(), "Packet must not be empty");
  const run = localPath(output, workspace);
  demand(
    !fs.existsSync(run),
    "Run already exists; choose a new revision directory",
  );
  const manifest = {
    format: "cnerd-review-packet",
    version: 1,
    clientId,
    profile,
    packetHash: digest(source),
    createdAt: new Date().toISOString(),
    reviewers: [...PROFILES[profile]],
    limits: { maxConcurrent: 2, maxRounds: 2, maxReviewerSeconds: 180 },
  };
  fs.mkdirSync(path.dirname(run), { recursive: true });
  fs.mkdirSync(run);
  const write = (name, content) =>
    fs.writeFileSync(path.join(run, name), content, { flag: "wx" });
  write("packet.md", source);
  write("manifest.json", JSON.stringify(manifest, null, 2) + "\n");
  for (const reviewer of manifest.reviewers) {
    write(
      `${reviewer}.template.json`,
      JSON.stringify(
        {
          clientId,
          reviewer,
          packetHash: manifest.packetHash,
          status: "not-run",
          sessionId: "",
          isolation: { parentHistory: false, evidence: "" },
          readiness: "insufficient-evidence",
          paraphrase: "",
          findings: [],
          limitations: [],
        },
        null,
        2,
      ) + "\n",
    );
  }
  return {
    run,
    ...manifest,
    notice:
      "No AI called. Sanitize before dispatch. This manifest is not an approval.",
  };
}

export function check(output, workspace = process.cwd()) {
  const run = localPath(output, workspace);
  const manifest = JSON.parse(readSmall(path.join(run, "manifest.json")));
  demand(
    manifest.format === "cnerd-review-packet" && manifest.version === 1,
    "Unsupported packet format",
  );
  demand(
    /^[a-z0-9][a-z0-9-]{0,63}$/.test(manifest.clientId),
    "Invalid client ID",
  );
  demand(Object.hasOwn(PROFILES, manifest.profile), "Invalid review profile");
  demand(
    JSON.stringify(manifest.reviewers) ===
      JSON.stringify(PROFILES[manifest.profile]),
    "Reviewer roster is incomplete or changed",
  );
  demand(
    digest(readSmall(path.join(run, "packet.md"))) === manifest.packetHash,
    "Packet changed; create a new review revision",
  );
  const blockers = [];
  const sessions = new Set();
  const nonempty = (value) =>
    typeof value === "string" && value.trim().length > 0;
  for (const reviewer of manifest.reviewers) {
    try {
      const report = JSON.parse(readSmall(path.join(run, `${reviewer}.json`)));
      demand(
        report.clientId === manifest.clientId &&
          report.reviewer === reviewer &&
          report.packetHash === manifest.packetHash,
        "Wrong client, reviewer or stale packet identity",
      );
      demand(report.status === "completed", "Review did not complete");
      demand(
        report.isolation?.parentHistory === false &&
          nonempty(report.isolation.evidence),
        "Missing fresh-context dispatch evidence",
      );
      demand(
        nonempty(report.sessionId) && !sessions.has(report.sessionId),
        "Missing or reused reviewer session identity",
      );
      sessions.add(report.sessionId);
      demand(report.readiness === "ready", "Reviewer is not ready");
      demand(nonempty(report.paraphrase), "Missing comprehension result");
      demand(
        Array.isArray(report.findings) &&
          Array.isArray(report.limitations) &&
          report.limitations.every(nonempty),
        "Malformed findings/limitations",
      );
      const ids = new Set();
      for (const finding of report.findings) {
        demand(
          ["blocker", "major", "minor"].includes(finding.severity),
          "Unknown severity",
        );
        demand(
          [
            "id",
            "location",
            "observation",
            "consequence",
            "correction",
            "evidence",
          ].every((key) => nonempty(finding[key])),
          "Incomplete finding",
        );
        demand(!ids.has(finding.id), "Duplicate finding ID");
        ids.add(finding.id);
        demand(
          finding.severity === "minor",
          `Unresolved ${finding.severity}: ${finding.id}`,
        );
      }
    } catch (error) {
      blockers.push(`${reviewer}: ${error.message}`);
    }
  }
  return {
    status: blockers.length
      ? "incomplete-or-needs-changes"
      : "mechanically-complete",
    clientId: manifest.clientId,
    packetHash: manifest.packetHash,
    blockers,
    notice:
      "Checks report structure and identity only. Does not prove truthful evidence, isolation, human approval, acceptance or delivery authorization.",
  };
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    const [command, ...args] = process.argv.slice(2);
    demand(
      (command === "prepare" && args.length === 4) ||
        (command === "check" && args.length === 1),
      "Usage: review-packet.mjs prepare SOURCE RUN_DIR CLIENT_ID audience|delivery OR check RUN_DIR",
    );
    const result = command === "prepare" ? prepare(...args) : check(...args);
    console.log(JSON.stringify(result, null, 2));
    if (command === "check" && result.blockers.length) process.exitCode = 1;
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
