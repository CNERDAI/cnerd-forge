import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { setImmediate as settle } from "node:timers/promises";
import test from "node:test";
import { JSDOM } from "jsdom";

const source = readFileSync(
  new URL("../src-tauri/src/native_qa_quality.js", import.meta.url),
  "utf8",
);
const attempt = "current-attempt";
function fixture({
  nonce = attempt,
  ready = "complete",
  ipc = true,
  outgoing = false,
  failDeliveries = 0,
  accepted = false,
  missing = false,
} = {}) {
  const dom = new JSDOM(
    `<section aria-label="Task quality">needs verification<details><summary>Verify, review</summary><label for="observation">Observation</label><textarea id="observation"></textarea><button ${accepted ? "" : "disabled"}>Accept deliverable</button><button>Refresh</button></details></section>`,
    {
      url: `https://tauri.localhost/?_cnerdQaQualityAttempt=${nonce}`,
      runScripts: "outside-only",
    },
  );
  const { window } = dom;
  Object.defineProperty(window.document, "readyState", {
    value: ready,
    configurable: true,
  });
  window.setTimeout = (callback) => queueMicrotask(callback);
  if (outgoing) window.__cnerdQaOutgoing = attempt;
  const reports = [];
  let clicks = 0;
  let rejected = 0;
  window.document
    .querySelectorAll("button")[1]
    .addEventListener("click", () => clicks++);
  const bridge = {
    invoke: async (_command, report) => {
      if (report.stage === "complete" && rejected++ < failDeliveries)
        throw new Error("temporary IPC failure");
      reports.push(structuredClone(report));
    },
  };
  if (ipc) window.__TAURI_INTERNALS__ = bridge;
  if (missing) window.document.body.innerHTML = "";
  return {
    window,
    reports,
    bridge,
    clicks: () => clicks,
    inject: () =>
      window.eval(
        source.replace("__CNERD_QA_ATTEMPT__", JSON.stringify(attempt)),
      ),
    close: () => window.close(),
  };
}

for (const [name, options] of Object.entries({
  stale: { nonce: "old" },
  outgoing: { outgoing: true },
  loading: { ready: "loading" },
  noIPC: { ipc: false },
})) {
  test(`probe waits for ${name} document without starting assertions`, async () => {
    const f = fixture(options);
    try {
      for (let i = 0; i < 5; i++) f.inject();
      await settle();
      assert.equal(f.reports.length, 0);
      assert.equal(f.clicks(), 0);
      assert.equal(f.window.__cnerdQaQuality, undefined);
    } finally {
      f.close();
    }
  });
}

test("dropped injection and delayed readiness recover; duplicate probes click once", async () => {
  const f = fixture({ ready: "loading", ipc: false });
  try {
    f.inject(); // A probe before navigation/IPC readiness is intentionally discarded.
    Object.defineProperty(f.window.document, "readyState", {
      value: "complete",
      configurable: true,
    });
    f.window.__TAURI_INTERNALS__ = f.bridge;
    f.inject();
    f.inject();
    await settle();
    f.inject();
    await settle();
    assert.equal(f.clicks(), 1);
    assert.deepEqual(
      f.reports.map((r) => r.stage),
      ["started", "complete"],
    );
    assert.equal(f.reports[1].pass, true);
    assert.equal(f.reports[1].attempt, attempt);
  } finally {
    f.close();
  }
});

test("terminal IPC delivery retry never repeats assertions or Refresh", async () => {
  const f = fixture({ failDeliveries: 1 });
  try {
    f.inject();
    await settle();
    assert.equal(f.reports.length, 1);
    f.inject();
    await settle();
    f.inject();
    await settle();
    assert.equal(f.clicks(), 1);
    assert.equal(f.reports.length, 2);
    assert.equal(f.reports[1].pass, true);
  } finally {
    f.close();
  }
});

for (const [name, options, error] of [
  [
    "unsafe acceptance",
    { accepted: true },
    "Unverified task allows acceptance",
  ],
  ["absent quality panel", { missing: true }, "Quality summary absent"],
]) {
  test(`reports ${name} as failure, without retrying assertions`, async () => {
    const f = fixture(options);
    try {
      f.inject();
      await settle();
      f.inject();
      await settle();
      const report = f.reports.at(-1);
      assert.equal(report.pass, false);
      assert.match(report.error, new RegExp(error));
      assert.equal(f.clicks(), 0);
      assert.equal(f.reports.length, 2);
    } finally {
      f.close();
    }
  });
}
