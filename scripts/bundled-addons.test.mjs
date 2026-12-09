import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, lstatSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";
import test from "node:test";

const root = fileURLToPath(
  new URL("../src-tauri/resources/skills/", import.meta.url),
);
const catalog = JSON.parse(
  readFileSync(path.join(root, "catalog.json"), "utf8"),
);

function filesUnder(directory, prefix = "") {
  return readdirSync(directory).flatMap((name) => {
    const filename = path.join(directory, name);
    const stat = lstatSync(filename);
    assert.ok(!stat.isSymbolicLink(), `Unexpected symlink: ${filename}`);
    return stat.isDirectory()
      ? filesUnder(filename, `${prefix}${name}/`)
      : [`${prefix}${name}`];
  });
}

for (const name of ["design-taste-frontend", "reverse-engineer-anything"]) {
  test(`${name} is an optional complete pinned upstream bundle`, () => {
    const entry = catalog.skills.find((skill) => skill.name === name);
    assert.ok(entry);
    assert.equal(entry.core, false);
    assert.equal(entry.optInOnly, true);
    assert.equal(
      catalog.skills.filter((skill) => skill.name === name).length,
      1,
    );
    const directory = path.join(root, name);
    const provenance = JSON.parse(
      readFileSync(path.join(directory, "CNERD-PROVENANCE.json"), "utf8"),
    );
    assert.match(provenance.resolvedCommit, /^[a-f0-9]{40}$/);
    assert.ok(
      entry.source.includes(
        `/tree/${provenance.resolvedCommit}/${provenance.sourcePath}`,
      ),
    );
    assert.equal(entry.license, "MIT");
    assert.equal(entry.version, provenance.bundleVersion);
    assert.match(
      readFileSync(path.join(directory, "SKILL.md"), "utf8"),
      new RegExp(`^---\\nname: ${name}\\n`),
    );
    assert.match(
      readFileSync(path.join(directory, "LICENSE"), "utf8"),
      /MIT License[\s\S]*Copyright/,
    );
    const files = filesUnder(directory);
    assert.deepEqual(
      files.sort(),
      [
        ...Object.keys(provenance.upstreamFiles),
        "CNERD-PROVENANCE.json",
      ].sort(),
    );
    assert.ok(files.length <= 500);
    let bytes = 0;
    for (const [relative, sha] of Object.entries(provenance.upstreamFiles)) {
      const contents = readFileSync(path.join(directory, relative));
      bytes += contents.length;
      const actual = createHash("sha1")
        .update(`blob ${contents.length}\0`)
        .update(contents)
        .digest("hex");
      assert.equal(actual, sha, `Upstream bytes changed: ${relative}`);
    }
    assert.ok(bytes < 16 * 1024 * 1024);
  });
}
