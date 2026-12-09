import { useEffect, useMemo, useState, type FormEvent } from "react";
import {
  AlertCircle,
  Check,
  LoaderCircle,
  ShieldCheck,
  Users,
  X,
} from "lucide-react";
import type {
  ProjectSetupFile,
  TeamRunTemplateId,
} from "../modules/core/types";

interface TeamRunDialogProps {
  projectName: string;
  agents: ProjectSetupFile[];
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onStart: (
    templateId: TeamRunTemplateId,
    agentNames: string[],
  ) => Promise<boolean>;
}

const nativeTeamRunsEnabled = false;

const templates: Array<{
  id: TeamRunTemplateId;
  name: string;
  description: string;
}> = [
  {
    id: "build",
    name: "Build",
    description: "Explore, implement, and validate a focused change.",
  },
  {
    id: "debug",
    name: "Debug",
    description: "Reproduce a problem, trace it, and verify the fix.",
  },
  {
    id: "review",
    name: "Review",
    description: "Run independent correctness and risk reviews.",
  },
  {
    id: "research",
    name: "Research",
    description: "Collect evidence from focused research lanes.",
  },
];

export function TeamRunDialog({
  projectName,
  agents,
  busy,
  error,
  onClose,
  onStart,
}: TeamRunDialogProps) {
  const [templateId, setTemplateId] = useState<TeamRunTemplateId>("build");
  const [selectedAgents, setSelectedAgents] = useState<string[]>([]);
  const safeAgents = useMemo(
    () =>
      agents.filter(
        (agent) =>
          agent.valid &&
          agent.metadata.some((entry) =>
            entry.toLowerCase().includes("sandbox: read-only"),
          ),
      ),
    [agents],
  );

  useEffect(() => {
    setSelectedAgents((current) =>
      current.filter((name) => safeAgents.some((agent) => agent.name === name)),
    );
  }, [safeAgents]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !busy) onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [busy, onClose]);

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    // Current native execution cannot enforce the advertised aggregate limits.
    if (!nativeTeamRunsEnabled || selectedAgents.length > 4) return;
    await onStart(templateId, selectedAgents);
  }

  function toggleAgent(name: string) {
    setSelectedAgents((current) =>
      current.includes(name)
        ? current.filter((candidate) => candidate !== name)
        : current.length < 4
          ? [...current, name]
          : current,
    );
  }

  return (
    <div
      className="dialog-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && !busy) onClose();
      }}
    >
      <section
        className="team-run-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="team-run-dialog-title"
      >
        <header className="decision-dialog-header">
          <div>
            <span className="workflow-eyebrow">
              <Users size={13} /> Supervised delegation
            </span>
            <h2 id="team-run-dialog-title">
              Collaborate · Lead and specialists
            </h2>
            <p>
              Native Team Runs for {projectName} are unavailable until aggregate
              limits can be enforced. Use supervised Discussions for
              collaboration.
            </p>
          </div>
          <button
            className="icon-button"
            type="button"
            onClick={onClose}
            disabled={busy}
            aria-label="Close Team Run"
          >
            <X size={17} />
          </button>
        </header>

        <form
          className="team-run-form"
          onSubmit={(event) => void handleSubmit(event)}
        >
          <label className="team-run-field">
            <span>Template</span>
            <select
              value={templateId}
              onChange={(event) =>
                setTemplateId(event.currentTarget.value as TeamRunTemplateId)
              }
              disabled={busy}
            >
              {templates.map((template) => (
                <option key={template.id} value={template.id}>
                  {template.name} · {template.description}
                </option>
              ))}
            </select>
          </label>

          <div className="team-run-budget">
            <span className="team-run-budget-title">Launch unavailable</span>
            <span>
              Agent, token, duration and read-only limits require native
              enforcement.
            </span>
          </div>

          <div className="team-run-agent-heading">
            <div>
              <strong>Read-only project agents</strong>
              <small>Select up to four from .codex/agents/*.toml.</small>
            </div>
            <span>{selectedAgents.length}/4</span>
          </div>
          <div className="team-run-agent-options">
            {safeAgents.length === 0 ? (
              <div className="team-run-empty">
                <ShieldCheck size={17} />
                <span>
                  No valid read-only Codex agents are available. Add{" "}
                  <code>sandbox_mode = &quot;read-only&quot;</code> to a project
                  agent file, then refresh Project Setup.
                </span>
              </div>
            ) : (
              safeAgents.map((agent) => {
                const checked = selectedAgents.includes(agent.name);
                return (
                  <label
                    className={`team-run-agent-option${checked ? " is-selected" : ""}`}
                    key={agent.id}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggleAgent(agent.name)}
                      disabled={
                        busy || (!checked && selectedAgents.length >= 4)
                      }
                    />
                    <span className="team-run-agent-check" aria-hidden="true">
                      {checked && <Check size={13} />}
                    </span>
                    <span className="team-run-agent-copy">
                      <strong>{agent.name}</strong>
                      <small>{agent.description}</small>
                    </span>
                  </label>
                );
              })
            )}
          </div>

          {error && (
            <p className="workflow-error" role="alert">
              <AlertCircle size={14} /> {error}
            </p>
          )}
          <footer className="team-run-actions">
            <span>
              Agent-to-agent discussion is structured through the Team Lead.
            </span>
            <div>
              <button
                className="button button-secondary"
                type="button"
                onClick={onClose}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="submit"
                disabled={busy || !nativeTeamRunsEnabled}
              >
                {busy ? (
                  <LoaderCircle className="is-spinning" size={15} />
                ) : (
                  <Users size={15} />
                )}
                Start collaboration
              </button>
            </div>
          </footer>
        </form>
      </section>
    </div>
  );
}
