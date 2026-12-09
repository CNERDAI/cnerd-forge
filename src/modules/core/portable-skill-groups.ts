import type { ProjectSetupFile } from "./types";

// A skill can be installed for several tools. Keep every file available for
// inspection and mutation, but show one navigation entry for that skill.
export function portableSkillGroups(files: ProjectSetupFile[]) {
  const groups = new Map<string, ProjectSetupFile[]>();
  for (const file of files) {
    const key = file.name.trim().toLowerCase() || file.path;
    const group = groups.get(key) ?? [];
    group.push(file);
    groups.set(key, group);
  }
  return [...groups.values()];
}
