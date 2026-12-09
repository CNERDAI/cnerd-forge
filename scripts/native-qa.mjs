import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  statSync,
  writeFileSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { packageRunner } from "./package-runner.mjs";

const repository = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);
const root = mkdtempSync(
  path.join(
    process.platform === "darwin" ? "/private/tmp" : os.tmpdir(),
    "cnerd-native-qa-",
  ),
);
writeFileSync(path.join(root, ".native-qa-profile"), "cnerd-native-qa-v1\n");
// mkdtemp creates a private 0700 root on Unix. Nothing points at real credentials.
const sentinel = path.join(root, "simulated-normal-data", "sentinel.txt");
mkdirSync(path.dirname(sentinel));
writeFileSync(sentinel, "normal-data sentinel must not change\n");
const hash = (filename) =>
  createHash("sha256").update(readFileSync(filename)).digest("hex");
const sentinelHash = hash(sentinel);
const normalRoot =
  process.platform === "darwin"
    ? path.join(
        os.homedir(),
        "Library",
        "Application Support",
        "com.cnerd.agentcenter",
      )
    : process.platform === "win32"
      ? path.join(process.env.APPDATA ?? "", "com.cnerd.agentcenter")
      : path.join(
          process.env.XDG_DATA_HOME ?? path.join(os.homedir(), ".local/share"),
          "com.cnerd.agentcenter",
        );
// Metadata only: never open the production database or read credentials.
const normalMetadata = () =>
  existsSync(normalRoot)
    ? readdirSync(normalRoot)
        .sort()
        .map((name) => {
          const value = statSync(path.join(normalRoot, name));
          return { name, size: value.size, mtimeMs: value.mtimeMs };
        })
    : [];
const originalMetadata = normalMetadata();
const qaConfig = JSON.parse(
  readFileSync(path.join(repository, "src-tauri/tauri.qa.conf.json")),
);
const buildEnvironment = {
  ...process.env,
  CNERD_QA_ROOT: root,
  TAURI_CONFIG: JSON.stringify(qaConfig),
};
// Runtime inherits only OS plumbing, never provider credentials or live-provider overrides.
const environment = Object.fromEntries(
  Object.entries(buildEnvironment).filter(([key]) =>
    [
      "PATH",
      "SystemRoot",
      "WINDIR",
      "COMSPEC",
      "PATHEXT",
      "TEMP",
      "TMP",
      "TMPDIR",
      "USER",
      "LOGNAME",
      "DISPLAY",
      "WAYLAND_DISPLAY",
      "XDG_RUNTIME_DIR",
      "LANG",
      "LC_ALL",
      "CNERD_QA_ROOT",
    ].includes(key),
  ),
);
environment.HOME = path.join(root, "home");
environment.USERPROFILE = environment.HOME;
environment.CNERD_CODEX_BIN = path.join(root, "forbidden-live-provider");
environment.CNERD_CLAUDE_BIN = environment.CNERD_CODEX_BIN;
const executableSuffix = process.platform === "win32" ? ".exe" : "";
const binaries = path.resolve(
  process.env.CARGO_TARGET_DIR ?? path.join(repository, "src-tauri/target"),
  "debug",
);
function command(executable, args, env = environment) {
  const result = spawnSync(executable, args, {
    cwd: repository,
    env,
    encoding: "utf8",
    timeout: 600_000,
    maxBuffer: 4 * 1024 * 1024,
  });
  if (result.status !== 0)
    throw new Error(
      `${executable} ${args.join(" ")} failed: ${result.stdout ?? ""}\n${result.stderr ?? result.error}`,
    );
  return result.stdout;
}
if (!process.argv.includes("--skip-build")) {
  // Production frontend version must match; QA activation is never passed into its build.
  for (const args of [["version:check"], ["build"]]) {
    const invocation = packageRunner(args);
    command(invocation.executable, invocation.args, process.env);
  }
  command(
    "cargo",
    [
      "build",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "--offline",
      "--features",
      "native-qa,tauri/custom-protocol",
      "--bins",
    ],
    buildEnvironment,
  );
}
const alive = (pid) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};
async function run(phase) {
  const child = spawn(
    path.join(binaries, `cnerd-agent-center${executableSuffix}`),
    ["--qa-smoke", ...(phase === "restart" ? ["--qa-restart"] : [])],
    { cwd: repository, env: environment, stdio: ["ignore", "pipe", "pipe"] },
  );
  let output = "";
  child.stderr.on("data", (chunk) => {
    output += chunk;
  });
  let exited = false;
  const completion = new Promise((resolve, reject) => {
    child.on("error", reject);
    child.on("exit", (code) => {
      exited = true;
      resolve(code);
    });
  });
  const timeout = setTimeout(() => child.kill("SIGKILL"), 75_000);
  try {
    if (phase === "first") {
      const deadline = Date.now() + 65_000;
      while (
        !existsSync(path.join(root, "ready.json")) &&
        !exited &&
        Date.now() < deadline
      )
        await new Promise((resolve) => setTimeout(resolve, 50));
      if (!existsSync(path.join(root, "ready.json")))
        throw new Error(
          `Native driver did not become ready: ${
            existsSync(path.join(root, "first.json"))
              ? readFileSync(path.join(root, "first.json"), "utf8")
              : output
          }`,
        );
      const cli = path.join(binaries, `cnerd${executableSuffix}`);
      const status = JSON.parse(command(cli, ["status", "--json"]));
      const projects = JSON.parse(command(cli, ["project", "list", "--json"]));
      assert.equal(
        status.appVersion,
        JSON.parse(readFileSync(path.join(repository, "package.json"))).version,
      );
      assert.equal(status.projectCount, 1);
      assert.equal(projects.length, 1);
      const tokenPath = path.join(root, "credentials/local-control.token");
      const originalToken = readFileSync(tokenPath);
      try {
        writeFileSync(tokenPath, "0".repeat(64));
        const invalid = spawnSync(cli, ["status", "--json"], {
          cwd: repository,
          env: environment,
          encoding: "utf8",
          timeout: 10_000,
        });
        assert.equal(invalid.status, 4, "Invalid QA token was not rejected");
      } finally {
        writeFileSync(tokenPath, originalToken);
      }
      writeFileSync(
        path.join(root, "cli.json"),
        JSON.stringify({ status, projects }, null, 2),
      );
      writeFileSync(path.join(root, "cli-complete"), "done\n");
    }
    assert.equal(await completion, 0, `Native ${phase} failed: ${output}`);
    const report = JSON.parse(readFileSync(path.join(root, `${phase}.json`)));
    assert.equal(report.pass, true, report.error);
    return report;
  } finally {
    clearTimeout(timeout);
    if (!exited) {
      child.kill("SIGKILL");
      await completion;
    }
    writeFileSync(path.join(root, `${phase}.log`), output);
  }
}
try {
  const first = await run("first");
  const restart = await run("restart");
  assert.equal(hash(sentinel), sentinelHash);
  assert.deepEqual(
    normalMetadata(),
    originalMetadata,
    "Production app-data metadata changed",
  );
  const pids = readFileSync(path.join(root, "provider-pids.txt"), "utf8")
    .trim()
    .split("\n")
    .map(Number);
  assert.ok(pids.length > 0);
  assert.ok(
    pids.every((pid) => !alive(pid)),
    "Scripted provider process survived shutdown",
  );
  const report = {
    pass: true,
    first,
    restart,
    sentinelPreserved: true,
    productionMetadataUnchanged: true,
    providerPidsReaped: pids,
    platform: process.platform,
    architecture: process.arch,
    evidenceRoot: root,
  };
  writeFileSync(
    path.join(root, "report.json"),
    JSON.stringify(report, null, 2),
  );
  console.log(JSON.stringify(report, null, 2));
} catch (error) {
  console.error(`Native QA failed; retained evidence: ${root}`);
  throw error;
}
