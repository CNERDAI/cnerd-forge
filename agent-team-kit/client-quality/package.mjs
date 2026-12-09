#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "../team-pack.mjs";

const root = path.dirname(fileURLToPath(import.meta.url));
export function createPack() {
  const agents = JSON.parse(
    fs.readFileSync(path.join(root, "agents.json"), "utf8"),
  );
  const skills = fs
    .readdirSync(path.join(root, "skills"), { withFileTypes: true })
    .filter((entry) => entry.name !== ".DS_Store")
    .map((entry) => {
      if (!entry.isDirectory() || entry.isSymbolicLink())
        throw Error(`Expected a real skill directory: ${entry.name}`);
      return entry.name;
    })
    .sort()
    .map((key) => {
      const folder = path.join(root, "skills", key);
      const content = fs.readFileSync(path.join(folder, "SKILL.md"), "utf8");
      function files(directory, prefix = "") {
        return fs
          .readdirSync(directory, { withFileTypes: true })
          .filter((entry) => entry.name !== ".DS_Store")
          .sort((a, b) => a.name.localeCompare(b.name))
          .flatMap((entry) => {
            if (entry.isSymbolicLink())
              throw Error("Skill symlinks are not portable");
            const name = prefix + entry.name;
            return entry.isDirectory()
              ? files(path.join(directory, entry.name), `${name}/`)
              : [
                  {
                    path: name,
                    encoding: "utf8",
                    contents: fs.readFileSync(
                      path.join(directory, entry.name),
                      "utf8",
                    ),
                  },
                ];
          });
      }
      return {
        key,
        name: key,
        description: content.match(/^description: (.+)$/m)[1],
        files: files(folder),
      };
    });
  return build({
    format: "cnerd-agent-team-pack",
    formatVersion: 1,
    packId: "cnerd-client-quality",
    packVersion: "1.0.2",
    category: "Client Onboarding and Production",
    team: {
      name: "CNERD Client Quality — Plan, Review, Build",
      purpose:
        "Supervised client onboarding and five production workflows with fresh audience review, evidence and human acceptance. Draft definitions for supervised trials; import does not start automation.",
      leadMemberKey: "client-quality-lead",
      members: agents.map((agent) => ({
        key: agent.key,
        sourceKind: "embedded-agent",
        sourceId: "",
        agentKey: agent.key,
        name: agent.name,
        isLead: agent.key === "client-quality-lead",
        included: true,
      })),
      sharedSkillKeys: skills.map((skill) => skill.key),
      bundledSkillIds: [],
    },
    agents,
    skills,
  });
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const [output, ...extra] = process.argv.slice(2);
  if (!output || extra.length)
    throw Error("Usage: node package.mjs NEW_OUTPUT.cnerd-team.json");
  fs.writeFileSync(output, JSON.stringify(createPack(), null, 2) + "\n", {
    flag: "wx",
  });
  console.log(`Created ${output}`);
}
