import { useCallback, useEffect, useRef, useState } from "react";
import type { RuntimeModel } from "../modules/core/types";
import { simpleForge } from "../modules/persistence/forge-simple";

export interface ModelCatalog {
  status: "idle" | "loading" | "ready" | "unavailable";
  models: RuntimeModel[];
  model: string;
  setModel: (id: string) => void;
  /** Load the model list once, the first time a panel needs it. */
  ensure: () => void;
  /** The model to send, or undefined to let Forge use its default. */
  chosen: string | undefined;
}

/** One lazily loaded model list and selection, shared by an editor's panels. */
export function useModelCatalog(): ModelCatalog {
  const [state, setState] = useState<{
    status: ModelCatalog["status"];
    models: RuntimeModel[];
  }>({ status: "idle", models: [] });
  const [model, setModel] = useState("");
  const started = useRef(false);
  const alive = useRef(true);

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const ensure = useCallback(() => {
    if (started.current) return;
    started.current = true;
    setState({ status: "loading", models: [] });
    simpleForge
      .listModels()
      .then((models) => {
        if (!alive.current) return;
        if (models.length === 0) {
          setState({ status: "unavailable", models: [] });
          return;
        }
        setState({ status: "ready", models });
        setModel(models.find(({ isDefault }) => isDefault)?.id ?? models[0].id);
      })
      .catch(() => {
        if (alive.current) setState({ status: "unavailable", models: [] });
      });
  }, []);

  return {
    ...state,
    model,
    setModel,
    ensure,
    chosen: state.status === "ready" && model ? model : undefined,
  };
}

const skillNamePattern = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

export function isValidSkillName(name: string) {
  return skillNamePattern.test(name);
}

export function suggestSkillName(name: string) {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

export function skillStarter(name: string) {
  const title = name
    .split("-")
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(" ");
  return `---
name: ${name}
description: Explain what this skill does and when an agent should use it.
---

# ${title}

## When to use

- Describe the situations where this skill applies.

## Steps

1. List the steps the agent should follow.
2. Say what a finished result looks like.
`;
}

/** The `name:` value in SKILL.md frontmatter, if there is one. */
export function frontmatterName(contents: string) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---/.exec(contents);
  if (!match) return null;
  const line = /^name:\s*["']?([^"'\r\n]*?)["']?\s*$/m.exec(match[1]);
  return line ? line[1] : null;
}
