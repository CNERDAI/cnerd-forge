import fs from "node:fs";
import path from "node:path";
import { verifyManifest } from "./release-manifest.mjs";

const root = "artifacts/release";
const manifests = fs
  .readdirSync(root)
  .filter((name) => name.startsWith("qualified-"))
  .map((name) => {
    const directory = path.join(root, name);
    return verifyManifest(
      JSON.parse(fs.readFileSync(path.join(directory, "manifest.json"))),
      directory,
    );
  });
const expected = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"];
if (
  manifests.length !== 2 ||
  new Set(manifests.map((m) => m.target)).size !== 2 ||
  manifests.some(
    (m) =>
      !expected.includes(m.target) ||
      m.sourceSha !== process.env.CNERD_CANDIDATE_SHA ||
      m.version !== process.env.CNERD_CANDIDATE_VERSION,
  )
)
  throw new Error("Both qualified platforms must agree with the candidate.");
fs.writeFileSync(
  path.join(root, "manifest.json"),
  JSON.stringify(
    {
      schemaVersion: 1,
      sourceSha: process.env.CNERD_CANDIDATE_SHA,
      version: process.env.CNERD_CANDIDATE_VERSION,
      productName: "CNerd Forge",
      platformManifests: manifests,
      installerQualification:
        "NOT VERIFIED; separate disposable-environment qualification required",
    },
    null,
    2,
  ) + "\n",
  { flag: "wx" },
);
