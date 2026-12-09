import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { build, validate } from "./team-pack.mjs";
const draft = JSON.parse(
  readFileSync(new URL("./examples/proposal-team.draft.json", import.meta.url)),
);
const example = JSON.parse(
  readFileSync(
    new URL("./examples/proposal-team.cnerd-team.json", import.meta.url),
  ),
);
test("example is reproducible and valid", () =>
  assert.deepEqual(build(draft), validate(example)));
test("UTF-8 and base64 measure decoded bytes", () => {
  const p = structuredClone(draft);
  p.skills[0].files.push({
    path: "notes.txt",
    encoding: "utf8",
    contents: "Café — 日本語",
  });
  p.skills[0].files.push({
    path: "asset.bin",
    encoding: "base64",
    contents: "AP8=",
  });
  const result = build(p);
  assert.equal(
    result.skills[0].files[1].bytes,
    Buffer.byteLength("Café — 日本語"),
  );
  assert.equal(result.skills[0].files[2].bytes, 2);
});
for (const [name, mutate, error] of [
  ["hash", (p) => (p.skills[0].files[0].sha256 = "0".repeat(64)), /SHA-256/],
  ["byte count", (p) => p.skills[0].files[0].bytes++, /byte count/],
  [
    "path traversal",
    (p) => (p.skills[0].files[0].path = "../SKILL.md"),
    /SKILL.md|unsafe/,
  ],
  [
    "absolute path",
    (p) => p.skills[0].files.push({ ...p.skills[0].files[0], path: "/bad" }),
    /unsafe/,
  ],
  ["unknown field", (p) => (p.extra = true), /unknown field/],
  [
    "missing agent",
    (p) => (p.team.members[0].agentKey = "missing"),
    /reference/,
  ],
  ["missing skill", (p) => p.team.sharedSkillKeys.push("missing"), /reference/],
  ["duplicate key", (p) => p.agents.push(p.agents[0]), /duplicate/],
  ["invalid lead", (p) => (p.team.members[1].isLead = true), /lead/],
  ["excluded lead", (p) => (p.team.members[0].included = false), /lead/],
  ["version", (p) => (p.formatVersion = 2), /expected/],
  [
    "members limit",
    (p) => (p.team.members = Array(33).fill(p.team.members[0])),
    /too many/,
  ],
  [
    "size limit",
    (p) => (p.agents[0].instructions = "a".repeat(16 * 1024 * 1024)),
    /16 MiB/,
  ],
  [
    "duplicate file",
    (p) => p.skills[0].files.push(p.skills[0].files[0]),
    /duplicate/,
  ],
])
  test(`reject ${name}`, () => {
    const p = structuredClone(example);
    mutate(p);
    assert.throws(() => validate(p), error);
  });
test("packaging rejects invalid skill frontmatter", () => {
  const p = structuredClone(draft);
  p.skills[0].files[0].contents =
    "---\nname: wrong\ndescription: useful\n---\nReal instructions";
  assert.throws(() => build(p), /frontmatter/);
});

test("skill names use the native importer's ASCII-only normalization", () => {
  for (const [name, slug] of [
    ["İdea Review", "dea-review"],
    ["Knowledge", "nowledge"],
    ["日本語", "team-skill"],
  ]) {
    const p = structuredClone(draft);
    p.skills[0].name = name;
    p.skills[0].files[0].contents = `---\nname: ${slug}\ndescription: Review supplied evidence.\n---\n\nCheck requirements and report missing evidence.\n`;
    assert.doesNotThrow(() => build(p));
  }
});
