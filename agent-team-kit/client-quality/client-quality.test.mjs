import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createPack } from "./package.mjs";
import { validate } from "../team-pack.mjs";
import {
  prepare,
  check,
} from "./skills/forge-plan-review/scripts/review-packet.mjs";

test("distributed pack exactly matches maintained definitions", () => {
  const pack = JSON.parse(
    fs.readFileSync(
      new URL("./CNERD-Client-Quality-1.0.2.cnerd-team.json", import.meta.url),
      "utf8",
    ),
  );
  assert.deepEqual(pack, createPack());
});

test("skill relative documentation links resolve inside their own bundle", () => {
  const root = path.dirname(fileURLToPath(import.meta.url));
  for (const skill of createPack().skills) {
    for (const file of skill.files.filter((item) =>
      item.path.endsWith(".md"),
    )) {
      for (const match of file.contents.matchAll(/\]\(([^)]+)\)/g)) {
        if (/^[a-z]+:/.test(match[1]) || match[1].startsWith("#")) continue;
        const target = path.posix.normalize(
          path.posix.join(
            path.posix.dirname(file.path),
            match[1].split("#")[0],
          ),
        );
        assert(!target.startsWith("../"));
        assert(
          fs.existsSync(path.join(root, "skills", skill.key, target)),
          `${skill.key}: ${target}`,
        );
      }
    }
  }
});

function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "forge-client-quality-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  fs.writeFileSync(
    path.join(root, "source.md"),
    "# Synthetic cafe\nCoffee subscription. Request available plans using the contact form.\n",
  );
  const manifest = prepare(
    "source.md",
    "runs/revision-1",
    "synthetic-cafe",
    "audience",
    root,
  );
  return { root, manifest, run: "runs/revision-1" };
}
function reports(f, change = () => {}) {
  for (const reviewer of f.manifest.reviewers) {
    const report = {
      clientId: "synthetic-cafe",
      reviewer,
      packetHash: f.manifest.packetHash,
      status: "completed",
      sessionId: `test-session-${reviewer}`,
      isolation: {
        parentHistory: false,
        evidence: "Synthetic unit-test attestation; not a real review",
      },
      readiness: "ready",
      paraphrase: "Coffee subscription with contact action.",
      findings: [],
      limitations: [],
    };
    change(report);
    fs.writeFileSync(
      path.join(f.manifest.run, `${reviewer}.json`),
      JSON.stringify(report),
    );
  }
}

test("pack validates and embeds every skill resource with real hashes", () => {
  const pack = createPack();
  assert.doesNotThrow(() => validate(pack));
  assert.equal(pack.agents.length, 8);
  assert.equal(pack.skills.length, 8);
  assert.equal(
    pack.agents.filter((agent) => agent.sandboxMode === "workspace-write")
      .length,
    1,
  );
  const core = pack.skills.find((skill) => skill.key === "forge-plan-review");
  assert(core.files.some((file) => file.path === "scripts/review-packet.mjs"));
  const broken = structuredClone(pack);
  broken.skills[0].files[0].contents += "changed";
  assert.throws(() => validate(broken));
});

test("new packet does not pass without actual report files", (t) => {
  const f = fixture(t);
  assert.equal(check(f.run, f.root).blockers.length, 4);
  assert.throws(
    () => prepare("source.md", f.run, "synthetic-cafe", "audience", f.root),
    /already exists/,
  );
});

test("complete synthetic reports pass structure only; packet mutation invalidates review", (t) => {
  const f = fixture(t);
  reports(f);
  assert.equal(check(f.run, f.root).status, "mechanically-complete");
  fs.appendFileSync(path.join(f.manifest.run, "packet.md"), "New guarantee.");
  assert.throws(() => check(f.run, f.root), /Packet changed/);
});

test("failed, wrong-client, stale and non-isolated reports never count as clean", (t) => {
  const f = fixture(t);
  for (const change of [
    (r) => {
      r.status = "not-run";
    },
    (r) => {
      r.clientId = "other-client";
    },
    (r) => {
      r.packetHash = "stale";
    },
    (r) => {
      r.isolation.parentHistory = true;
    },
    (r) => {
      r.isolation.evidence = "";
    },
    (r) => {
      r.readiness = "insufficient-evidence";
    },
  ]) {
    reports(f, change);
    assert.equal(check(f.run, f.root).blockers.length, 4);
  }
});

test("shared reviewer sessions and changed roster cannot silently pass", (t) => {
  const f = fixture(t);
  reports(f, (r) => {
    r.sessionId = "same-session";
  });
  assert.equal(check(f.run, f.root).blockers.length, 3);
  const manifest = JSON.parse(
    fs.readFileSync(path.join(f.manifest.run, "manifest.json")),
  );
  manifest.reviewers.pop();
  fs.writeFileSync(
    path.join(f.manifest.run, "manifest.json"),
    JSON.stringify(manifest),
  );
  assert.throws(() => check(f.run, f.root), /roster/);
});

test("blocking and malformed findings stay blocked despite a ready label", (t) => {
  const f = fixture(t);
  for (const severity of ["blocker", "major", "unknown"]) {
    reports(f, (r) => {
      r.findings = [
        {
          id: "f1",
          severity,
          location: "CTA",
          observation: "Dead form",
          consequence: "Cannot sign up",
          correction: "Wire handler",
          evidence: "Observed in fixture",
        },
      ];
    });
    assert.equal(check(f.run, f.root).blockers.length, 4);
  }
  reports(f, (r) => {
    r.findings = [{}];
  });
  assert.equal(check(f.run, f.root).blockers.length, 4);
});

test("writes cannot escape workspace or follow symlinks", (t) => {
  const f = fixture(t);
  assert.throws(
    () =>
      prepare("source.md", "../outside", "synthetic-cafe", "audience", f.root),
    /inside/,
  );
  fs.symlinkSync(os.tmpdir(), path.join(f.root, "escape"));
  assert.throws(
    () =>
      prepare(
        "source.md",
        "escape/new-run",
        "synthetic-cafe",
        "audience",
        f.root,
      ),
    /Symlink/,
  );
  fs.symlinkSync(
    path.join(f.root, "does-not-exist"),
    path.join(f.root, "dangling"),
  );
  assert.throws(
    () =>
      prepare(
        "source.md",
        "dangling/new-run",
        "synthetic-cafe",
        "audience",
        f.root,
      ),
    /Symlink/,
  );
});

test("report symlinks and oversized source packets are rejected", (t) => {
  const f = fixture(t);
  fs.symlinkSync(
    path.join(f.root, "source.md"),
    path.join(f.manifest.run, "cold-scroller.json"),
  );
  assert(
    check(f.run, f.root).blockers.some((value) =>
      value.includes("regular file"),
    ),
  );
  fs.writeFileSync(path.join(f.root, "large.md"), "x".repeat(65537));
  assert.throws(
    () =>
      prepare("large.md", "runs/large", "synthetic-cafe", "delivery", f.root),
    /64 KiB/,
  );
});
