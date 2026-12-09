import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { secretFindings } from "./release-security.mjs";

const root = process.cwd();
const failures = [];

function fail(message) {
  failures.push(message);
}

const candidateFiles = [
  ...new Set(
    execFileSync(
      "git",
      ["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
      {
        cwd: root,
        encoding: "utf8",
      },
    )
      .split("\0")
      .filter(
        (relative) => relative && fs.existsSync(path.join(root, relative)),
      ),
  ),
];

const forbiddenPaths = [
  /(^|\/)\.env(?:\.|$)/i,
  /(^|\/)(?:id_rsa|id_ed25519)$/i,
  /(^|\/)(?:credentials?|secrets?)(?:\.[^/]*)?$/i,
  /\.(?:db|jks|key|keystore|mobileprovision|p12|pem|pfx|provisionprofile|sqlite|sqlite3)$/i,
  /(?:^|\/)service-account[^/]*\.json$/i,
];

for (const relative of candidateFiles) {
  if (relative === ".env.example" || relative === ".npmrc.example") continue;
  if (/\.(?:dmg|exe|msi)$/i.test(relative)) {
    fail(`Release candidate includes an installer or executable: ${relative}`);
  }
  if (forbiddenPaths.some((pattern) => pattern.test(relative))) {
    fail(`Release candidate includes a sensitive file type: ${relative}`);
  }
}

for (const relative of candidateFiles) {
  const absolute = path.join(root, relative);
  const stat = fs.statSync(absolute);
  if (!stat.isFile() || stat.size > 5 * 1024 * 1024) continue;
  const bytes = fs.readFileSync(absolute);
  if (bytes.includes(0)) continue;
  const text = bytes.toString("utf8");
  for (const finding of secretFindings(relative, text)) fail(finding);
}

const workflows = candidateFiles.filter(
  (relative) =>
    relative.startsWith(".github/workflows/") && /\.ya?ml$/i.test(relative),
);
for (const relative of workflows) {
  const text = fs.readFileSync(path.join(root, relative), "utf8");
  if (/\bpull_request_target\s*:/m.test(text)) {
    fail(`Unsafe pull_request_target trigger found in ${relative}`);
  }
  for (const match of text.matchAll(/^\s*uses:\s*([^\s#]+)(?:\s*#.*)?$/gm)) {
    const reference = match[1];
    if (reference.startsWith("./") || /@[0-9a-f]{40}$/i.test(reference))
      continue;
    fail(
      `GitHub Action is not pinned to a commit in ${relative}: ${reference}`,
    );
  }
}

const tauriConfig = JSON.parse(
  fs.readFileSync(path.join(root, "src-tauri/tauri.conf.json"), "utf8"),
);
const csp = tauriConfig?.app?.security?.csp;
if (typeof csp !== "string" || !csp.includes("default-src 'self'")) {
  fail("Tauri CSP must retain default-src 'self'.");
}
if (/script-src[^;]*'unsafe-(?:inline|eval)'/i.test(csp)) {
  fail("Tauri CSP must not allow unsafe inline or evaluated scripts.");
}

const releaseWorkflow = fs.readFileSync(
  path.join(root, ".github/workflows/release.yml"),
  "utf8",
);
const downloadsUrl = "https://forge.cnerd.ai/downloads/";
const draftCommand = releaseWorkflow.match(
  /^\s*(gh release create [^\n]+)$/m,
)?.[1];
if (!draftCommand || !/ --draft\b/.test(draftCommand)) {
  fail("Release workflow must create a draft for review before publication.");
}
if (
  !draftCommand?.includes(downloadsUrl) ||
  /\.(?:dmg|exe|msi|zip)\b/i.test(draftCommand)
) {
  fail(
    "Release drafts must link to the verified download page and omit installer attachments.",
  );
}
if (!releaseWorkflow.includes("github.event.repository.private == true")) {
  fail("Release packaging must run only in the private repository.");
}
if (!releaseWorkflow.includes("needs: [security, validation]")) {
  fail("Release packaging must depend on the security gate.");
}
for (const required of [
  "node scripts/release-candidate.mjs",
  "pnpm test:native",
  "pnpm qa:native",
  "pnpm format && pnpm lint && pnpm test && pnpm build",
  "node scripts/release-manifest.mjs",
  "node scripts/release-dossier.mjs",
  "environment: desktop-release",
]) {
  if (!releaseWorkflow.includes(required))
    fail(`Release workflow is missing a required gate: ${required}`);
}
if (
  /--clobber\b|--no-sign\b|continue-on-error:\s*true|releaseDraft:\s*false/.test(
    releaseWorkflow,
  )
) {
  fail(
    "Release workflow must not bypass validation/signing or overwrite release assets.",
  );
}

const readme = fs.readFileSync(path.join(root, "README.md"), "utf8");
if (
  !readme.includes(downloadsUrl) ||
  /\/releases\/download\/[^\s"')]+\.(?:dmg|exe|msi|zip)\b/i.test(readme)
) {
  fail(
    "README must direct installer downloads through the Forge email verification page.",
  );
}

if (failures.length > 0) {
  for (const failure of failures) console.error(`- ${failure}`);
  process.exit(1);
}

console.log(
  `Release security checks passed for ${candidateFiles.length} release-candidate files and ${workflows.length} workflows.`,
);
