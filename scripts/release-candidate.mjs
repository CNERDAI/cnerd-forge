import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export function verifyCandidate(root, sha, version) {
  if (!/^[a-f0-9]{40}$/.test(sha ?? ""))
    throw new Error("A full candidate SHA is required.");
  if (!/^\d+\.\d+\.\d+$/.test(version ?? ""))
    throw new Error("A release version is required.");
  const git = (...args) =>
    execFileSync("git", args, { cwd: root, encoding: "utf8" }).trim();
  if (git("rev-parse", "HEAD") !== sha)
    throw new Error("Candidate HEAD changed.");
  if (git("rev-parse", `refs/tags/v${version}^{commit}`) !== sha)
    throw new Error("Release tag disagrees with candidate SHA.");
  if (git("status", "--porcelain", "--untracked-files=normal"))
    throw new Error("Candidate checkout is dirty.");
  const pkg = JSON.parse(fs.readFileSync(path.join(root, "package.json")));
  const config = JSON.parse(
    fs.readFileSync(path.join(root, "src-tauri/tauri.conf.json")),
  );
  if (
    pkg.version !== version ||
    config.version !== version ||
    config.productName !== "CNerd Forge" ||
    config.identifier !== "com.cnerd.agentcenter"
  )
    throw new Error("Candidate version or production identity disagrees.");
  execFileSync(process.execPath, ["scripts/verify-version.mjs"], {
    cwd: root,
    stdio: "pipe",
  });
  return {
    sourceSha: sha,
    version,
    tag: `v${version}`,
    productName: config.productName,
  };
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    const sha = process.env.CNERD_CANDIDATE_SHA;
    if (process.env.GITHUB_SHA && process.env.GITHUB_SHA !== sha)
      throw new Error(
        "Dispatch the workflow from the exact candidate tag/ref.",
      );
    console.log(
      JSON.stringify(
        verifyCandidate(
          process.cwd(),
          sha,
          process.env.CNERD_CANDIDATE_VERSION,
        ),
      ),
    );
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
