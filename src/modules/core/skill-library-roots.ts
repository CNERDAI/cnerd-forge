export interface SkillLibraryRootReview {
  decision: "accept" | "confirm" | "reject";
  message?: string;
}

function normalizePath(value: string) {
  const normalized = value.trim().replace(/\\/g, "/").replace(/\/+$/, "");
  return normalized || "/";
}

function comparisonPath(value: string) {
  return normalizePath(value).toLocaleLowerCase();
}

function containsPath(parent: string, child: string) {
  return child === parent || child.startsWith(`${parent}/`);
}

function looksLikeFocusedSkillRoot(value: string) {
  const normalized = normalizePath(value);
  return /\/skills$/i.test(normalized);
}

export function reviewSkillLibraryRoot(
  candidate: string,
  existingRoots: string[],
): SkillLibraryRootReview {
  const normalizedCandidate = comparisonPath(candidate);
  const overlap = existingRoots.find((root) => {
    const normalizedRoot = comparisonPath(root);
    return (
      containsPath(normalizedCandidate, normalizedRoot) ||
      containsPath(normalizedRoot, normalizedCandidate)
    );
  });

  if (overlap) {
    const normalizedOverlap = comparisonPath(overlap);
    if (normalizedCandidate === normalizedOverlap) {
      return {
        decision: "reject",
        message: "That folder is already included in the skill scan.",
      };
    }
    if (containsPath(normalizedCandidate, normalizedOverlap)) {
      return {
        decision: "reject",
        message: `Choose a narrower folder. ${overlap} is already scanned inside the selected folder, so adding its parent would duplicate work.`,
      };
    }
    return {
      decision: "reject",
      message: `That folder is already covered by ${overlap}. Stop scanning the broader folder first if you want to replace it with this narrower source.`,
    };
  }

  if (!looksLikeFocusedSkillRoot(candidate)) {
    return {
      decision: "confirm",
      message:
        "This is broader than a standard .agents/skills, .codex/skills, or .claude/skills folder. It may scan unrelated projects, archives, or worktrees and produce ambiguous results.",
    };
  }

  return { decision: "accept" };
}
