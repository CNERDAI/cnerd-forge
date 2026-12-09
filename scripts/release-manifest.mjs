import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { verifyCandidate } from "./release-candidate.mjs";
import { verifyCliBinary, verifyCliVersionOutput } from "./cli-sidecar.mjs";

export function digestFile(filename) {
  const hash = createHash("sha256");
  const buffer = Buffer.alloc(64 * 1024);
  const fd = fs.openSync(filename, "r");
  try {
    let n;
    while ((n = fs.readSync(fd, buffer))) hash.update(buffer.subarray(0, n));
  } finally {
    fs.closeSync(fd);
  }
  return hash.digest("hex");
}

export function verifyManifest(manifest, directory) {
  if (
    manifest.schemaVersion !== 1 ||
    !/^[a-f0-9]{40}$/.test(manifest.sourceSha) ||
    !/^\d+\.\d+\.\d+$/.test(manifest.version) ||
    manifest.productName !== "CNerd Forge" ||
    manifest.qualification !== "signed-platform-package"
  )
    throw new Error("Invalid qualified artifact manifest.");
  if (!Array.isArray(manifest.artifacts) || !manifest.artifacts.length)
    throw new Error("Missing artifacts.");
  for (const item of manifest.artifacts) {
    if (
      path.basename(item.name) !== item.name ||
      !item.name.includes(manifest.version) ||
      !/^[a-f0-9]{64}$/.test(item.sha256)
    )
      throw new Error("Invalid artifact identity.");
    const file = path.join(directory, item.name);
    if (
      fs.statSync(file).size !== item.bytes ||
      digestFile(file) !== item.sha256
    )
      throw new Error(`Artifact changed: ${item.name}`);
  }
  return manifest;
}

export function createReleaseManifest(root, target, candidate) {
  const run = (command, args) =>
    execFileSync(command, args, {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  const base = path.join(root, "src-tauri/target", target, "release");
  const mac = target === "aarch64-apple-darwin";
  if (!mac && target !== "x86_64-pc-windows-msvc")
    throw new Error("Unsupported release target.");
  const bundle = path.join(base, "bundle", mac ? "dmg" : "nsis");
  const installers = fs
    .readdirSync(bundle)
    .filter(
      (name) =>
        name.endsWith(mac ? ".dmg" : "-setup.exe") &&
        name.includes(candidate.version),
    );
  if (installers.length !== 1)
    throw new Error("Expected exactly one current installer.");
  const installer = path.join(bundle, installers[0]);
  let app = mac
    ? path.join(base, "bundle/macos/CNerd Forge.app")
    : path.join(base, "cnerd-agent-center.exe");
  let cli = mac
    ? path.join(app, "Contents/MacOS/cnerd")
    : path.join(root, "src-tauri/binaries", `cnerd-${target}.exe`);
  // Tauri restores the unpatched build EXE after NSIS packaging and may
  // include the target-directory CLI as well as the staged sidecar. Verify
  // the exact final installer payload, rather than those intermediate files.
  let extracted;
  if (!mac) {
    extracted = fs.mkdtempSync(path.join(os.tmpdir(), "forge-nsis-payload-"));
    const sevenZip = path.join(
      process.env.ProgramFiles || "C:\\Program Files",
      "7-Zip",
      "7z.exe",
    );
    run(sevenZip, ["x", installer, `-o${extracted}`, "-y"]);
    app = path.join(extracted, "cnerd-agent-center.exe");
    cli = path.join(extracted, "cnerd.exe");
  }
  verifyCliBinary(cli, target);
  const cliVersion = run(cli, ["--version"]).trim();
  verifyCliVersionOutput(cliVersion, candidate.version);
  if (mac) {
    const plist = path.join(app, "Contents/Info.plist");
    for (const [key, value] of [
      ["CFBundleShortVersionString", candidate.version],
      ["CFBundleName", "CNerd Forge"],
      ["CFBundleIdentifier", "com.cnerd.agentcenter"],
    ]) {
      if (
        run("/usr/libexec/PlistBuddy", [
          "-c",
          `Print :${key}`,
          plist,
        ]).trim() !== value
      )
        throw new Error(`Bundle ${key} disagrees.`);
    }
    for (const file of [app, cli, installer]) {
      run("codesign", [
        "--verify",
        "--strict",
        "--verbose=2",
        ...(file === app ? ["--deep"] : []),
        file,
      ]);
      // codesign writes display output to stderr; verification alone allows ad-hoc signatures.
      const display = execFileSync("codesign", ["-dv", "--verbose=4", file], {
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
      });
      void display;
    }
    run("/bin/bash", ["scripts/verify-macos-release.sh", app, cli, installer]);
  } else {
    run("pwsh", [
      "-NoProfile",
      "-File",
      "scripts/verify-windows-release.ps1",
      "-App",
      app,
      "-Cli",
      cli,
      "-Installer",
      installer,
      "-Version",
      candidate.version,
    ]);
  }
  const output = path.join(root, "artifacts/release", target);
  fs.mkdirSync(output, { recursive: true });
  const name = `CNerd-Forge_${candidate.version}_${mac ? "darwin_aarch64.dmg" : "windows_x64-setup.exe"}`;
  fs.copyFileSync(
    installer,
    path.join(output, name),
    fs.constants.COPYFILE_EXCL,
  );
  const manifest = {
    schemaVersion: 1,
    ...candidate,
    target,
    qualification: "signed-platform-package",
    artifacts: [
      {
        name,
        bytes: fs.statSync(installer).size,
        sha256: digestFile(installer),
      },
    ],
    executableSha256: {
      app: digestFile(
        mac ? path.join(app, "Contents/MacOS/cnerd-agent-center") : app,
      ),
      cli: digestFile(cli),
    },
    signing: mac
      ? "Developer ID; notarized and stapled; Gatekeeper accepted"
      : process.env.WINDOWS_SIGNING_PROVIDER === "azure"
        ? "Authenticode; exact Azure-verified publisher subject; timestamped"
        : "Authenticode; expected publisher thumbprint; timestamped",
  };
  fs.writeFileSync(
    path.join(output, "manifest.json"),
    JSON.stringify(manifest, null, 2) + "\n",
    { flag: "wx" },
  );
  fs.writeFileSync(
    path.join(output, `${name}.sha256`),
    `${manifest.artifacts[0].sha256}  ${name}\n`,
    { flag: "wx" },
  );
  const verified = verifyManifest(manifest, output);
  if (extracted) fs.rmSync(extracted, { recursive: true, force: true });
  return verified;
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    const candidate = verifyCandidate(
      process.cwd(),
      process.env.CNERD_CANDIDATE_SHA,
      process.env.CNERD_CANDIDATE_VERSION,
    );
    console.log(
      JSON.stringify(
        createReleaseManifest(
          process.cwd(),
          process.env.CNERD_BUILD_TARGET,
          candidate,
        ),
        null,
        2,
      ),
    );
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
