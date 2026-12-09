#!/usr/bin/env node
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";
const schema = JSON.parse(
  readFileSync(new URL("./team-pack.schema.json", import.meta.url), "utf8"),
);
const MAX = 16 * 1024 * 1024;
function check(ok, message) {
  if (!ok) throw new Error(message);
}
// Implements the keywords used by the bundled schema. Semantic validation follows below.
function structure(value, rule, at = "$") {
  if (rule.$ref)
    return structure(value, schema.$defs[rule.$ref.split("/").at(-1)], at);
  if ("const" in rule)
    check(
      value === rule.const,
      `${at}: expected ${JSON.stringify(rule.const)}`,
    );
  if (rule.type) {
    const types = [].concat(rule.type);
    check(
      types.some((t) =>
        t === "null"
          ? value === null
          : t === "array"
            ? Array.isArray(value)
            : t === "integer"
              ? Number.isSafeInteger(value)
              : t === "object"
                ? value !== null &&
                  typeof value === "object" &&
                  !Array.isArray(value)
                : typeof value === t,
      ),
      `${at}: expected ${types.join(" or ")}`,
    );
  }
  if (rule.enum)
    check(rule.enum.includes(value), `${at}: expected ${rule.enum.join(", ")}`);
  if (typeof value === "string") {
    if (rule.minLength)
      check(value.trim().length >= rule.minLength, `${at}: cannot be empty`);
    if (rule.pattern)
      check(new RegExp(rule.pattern).test(value), `${at}: invalid format`);
  }
  if (typeof value === "number") {
    if (rule.minimum !== undefined)
      check(value >= rule.minimum, `${at}: must be >= ${rule.minimum}`);
    if (rule.maximum !== undefined)
      check(value <= rule.maximum, `${at}: must be <= ${rule.maximum}`);
  }
  if (Array.isArray(value)) {
    if (rule.maxItems)
      check(value.length <= rule.maxItems, `${at}: too many entries`);
    value.forEach((v, i) => structure(v, rule.items, `${at}[${i}]`));
  } else if (value !== null && typeof value === "object") {
    for (const key of rule.required ?? [])
      check(key in value, `${at}.${key}: required`);
    for (const [key, v] of Object.entries(value)) {
      check(key in rule.properties, `${at}.${key}: unknown field`);
      structure(v, rule.properties[key], `${at}.${key}`);
    }
  }
}
function unique(values, label) {
  check(
    new Set(values).size === values.length,
    `${label}: duplicate keys/references`,
  );
}
function decode(file) {
  check(
    typeof file.contents === "string",
    `${file.path}: contents must be a string`,
  );
  check(
    ["utf8", "base64"].includes(file.encoding),
    `${file.path}: unsupported encoding`,
  );
  if (file.encoding === "base64")
    check(
      /^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(
        file.contents,
      ),
      `${file.path}: invalid base64`,
    );
  const bytes = Buffer.from(
    file.contents,
    file.encoding === "utf8" ? "utf8" : "base64",
  );
  if (file.encoding === "base64")
    check(
      bytes.toString("base64") === file.contents,
      `${file.path}: invalid base64 padding`,
    );
  return bytes;
}
const digest = (bytes) =>
  `sha256:${createHash("sha256").update(bytes).digest("hex")}`;
export function validate(pack) {
  structure(pack, schema);
  check(
    Buffer.byteLength(JSON.stringify(pack, null, 2) + "\n") <= MAX,
    "Pack exceeds 16 MiB",
  );
  const agents = pack.agents ?? [],
    skills = pack.skills ?? [],
    team = pack.team;
  const shared = team.sharedSkillKeys ?? [],
    bundled = team.bundledSkillIds ?? [];
  unique(
    agents.map((x) => x.key),
    "agents",
  );
  unique(
    skills.map((x) => x.key),
    "skills",
  );
  unique(
    team.members.map((x) => x.key),
    "members",
  );
  unique(shared, "sharedSkillKeys");
  unique(bundled, "bundledSkillIds");
  check(shared.length + bundled.length <= 64, "At most 64 shared skills");
  check(
    !shared.some((key) => bundled.includes(key)),
    "Skill cannot be both embedded and bundled",
  );
  const lead = team.members.filter((m) => m.included !== false && m.isLead);
  check(
    lead.length === 1 && lead[0].key === team.leadMemberKey,
    "Exactly one included lead must match leadMemberKey",
  );
  for (const m of team.members)
    check(
      m.sourceKind === "embedded-agent"
        ? agents.some((a) => a.key === m.agentKey)
        : m.sourceId.trim(),
      `${m.key}: missing agent reference`,
    );
  for (const key of shared)
    check(
      skills.some((s) => s.key === key),
      `${key}: missing shared skill reference`,
    );
  let files = 0,
    bytes = 0;
  for (const skill of skills) {
    check(
      skill.bundledSkillId != null
        ? skill.bundledSkillId.trim() && !skill.files.length
        : skill.files.some((f) => f.path === "SKILL.md"),
      `${skill.key}: provide SKILL.md or a bundled reference, never both`,
    );
    unique(
      skill.files.map((f) => f.path),
      `${skill.key} files`,
    );
    for (const file of skill.files) {
      check(
        file.path &&
          !file.path.startsWith("/") &&
          !file.path.includes("\\") &&
          file.path[1] !== ":" &&
          !file.path.split("/").some((p) => p === ".." || p === "." || !p),
        `${file.path}: unsafe or noncanonical relative path`,
      );
      const data = decode(file);
      files++;
      bytes += data.length;
      check(data.length === file.bytes, `${file.path}: byte count mismatch`);
      check(
        file.sha256.replace(/^sha256:/, "") === digest(data).slice(7),
        `${file.path}: SHA-256 mismatch`,
      );
      if (file.path === "SKILL.md") {
        const text = new TextDecoder("utf-8", { fatal: true }).decode(data);
        const match = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n([\s\S]+)$/);
        const safeName =
          skill.name
            .trim()
            .replace(/[A-Z]/g, (letter) => letter.toLowerCase())
            .replace(/[^a-z0-9]+/g, "-")
            .replace(/^-|-$/g, "") || "team-skill";
        check(
          match &&
            text.trim().length >= 32 &&
            match[2].trim() &&
            match[1]
              .split(/\r?\n/)
              .some(
                (l) => l.startsWith("name:") && l.slice(5).trim() === safeName,
              ) &&
            match[1]
              .split(/\r?\n/)
              .some((l) => l.startsWith("description:") && l.slice(12).trim()),
          `${skill.key}: invalid SKILL.md frontmatter/name/body`,
        );
      }
    }
  }
  check(
    files <= 500 && bytes <= MAX,
    "Pack exceeds 500 files or 16 MiB decoded content",
  );
  return pack;
}
export function build(draft) {
  const pack = structuredClone(draft);
  for (const skill of pack.skills ?? [])
    for (const file of skill.files ?? []) {
      const bytes = decode(file);
      file.bytes = bytes.length;
      file.sha256 = digest(bytes);
    }
  return validate(pack);
}
if (
  process.argv[1] &&
  resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    const [command, input, output, ...extra] = process.argv.slice(2);
    check(
      input &&
        !extra.length &&
        (command === "validate" ? !output : command === "build" && output),
      "Usage: node team-pack.mjs validate PACK | build DRAFT OUTPUT.cnerd-team.json",
    );
    const raw = readFileSync(input);
    check(raw.length <= MAX, "Input exceeds 16 MiB");
    const pack = JSON.parse(raw);
    if (command === "validate") {
      validate(pack);
      console.log(
        "Valid Team Pack v1. Review in CNerd Forge before installing.",
      );
    } else {
      check(
        output.endsWith(".cnerd-team.json"),
        "Output must end with .cnerd-team.json",
      );
      const result = build(pack);
      writeFileSync(output, JSON.stringify(result, null, 2) + "\n", {
        flag: "wx",
      });
      console.log(
        `Created ${output}. Review in CNerd Forge before installing.`,
      );
    }
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
