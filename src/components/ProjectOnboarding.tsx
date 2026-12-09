import { useEffect, useState } from "react";
import {
  ArrowLeft,
  Bot,
  Check,
  Code2,
  LoaderCircle,
  MessageCircle,
  Plus,
  Sparkles,
  Users,
} from "lucide-react";
import type {
  AgentGroup,
  AgentLibraryEntry,
  Project,
} from "../modules/core/types";
import { backend, errorMessage } from "../modules/persistence/backend";
import { AgentGroupsPanel } from "./AgentGroupsPanel";

interface ProjectOnboardingProps {
  project: Project;
  agentLibrary: AgentLibraryEntry[];
  onProjectUpdated: (project: Project) => void;
  onOpenAgents: () => void;
  onOpenSkills: () => void;
}

export function ProjectOnboarding({
  project,
  agentLibrary,
  onProjectUpdated,
  onOpenAgents,
  onOpenSkills,
}: ProjectOnboardingProps) {
  const [groups, setGroups] = useState<AgentGroup[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [recommendedId, setRecommendedId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setBusy(true);
    backend
      .listAgentGroups(false)
      .then((nextGroups) =>
        setGroups(nextGroups.filter((group) => group.state === "active")),
      )
      .catch((nextError) => setError(errorMessage(nextError)))
      .finally(() => setBusy(false));
  }, [project.id]);

  useEffect(() => {
    let disposed = false;
    setRecommendedId(null);
    void backend
      .recommendAgentGroup(project.id)
      .then((groupId) => {
        if (!disposed) setRecommendedId(groupId);
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
    };
  }, [project.id]);

  async function useSelectedGroup() {
    if (!selectedId) return;
    setBusy(true);
    setError(null);
    try {
      const preview = await backend.previewAgentGroupApplication(
        project.id,
        selectedId,
      );
      if (preview.blockers.length > 0) {
        setError(preview.blockers.join(" "));
        return;
      }
      onProjectUpdated(
        await backend.applyAgentGroup(
          project.id,
          selectedId,
          preview.previewFingerprint,
        ),
      );
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  async function continueWithoutTeam() {
    setBusy(true);
    setError(null);
    try {
      onProjectUpdated(await backend.continueWithoutAgentGroup(project.id));
    } catch (nextError) {
      setError(errorMessage(nextError));
    } finally {
      setBusy(false);
    }
  }

  if (creating) {
    return (
      <div className="project-onboarding-shell">
        <header className="project-onboarding-compact-header">
          <button
            className="button button-ghost"
            type="button"
            onClick={() => setCreating(false)}
          >
            <ArrowLeft size={14} /> Back to team selection
          </button>
          <span>{project.name}</span>
        </header>
        <AgentGroupsPanel
          project={project}
          agentLibrary={agentLibrary}
          onboarding
          onProjectUpdated={onProjectUpdated}
          onOpenAgents={onOpenAgents}
          onOpenSkills={onOpenSkills}
        />
      </div>
    );
  }

  return (
    <main className="project-onboarding-shell">
      <section
        className="project-onboarding"
        aria-labelledby="project-onboarding-title"
      >
        <div className="project-onboarding-mark">
          <Sparkles size={22} />
        </div>
        <span className="eyebrow">Set up {project.name}</span>
        <h1 id="project-onboarding-title">
          What kind of project are you running?
        </h1>
        <p className="project-onboarding-lede">
          Choose a reusable team. Its default agent and shared skills become
          this project's starting point, while anything you add manually stays
          yours.
        </p>

        {error && <div className="inline-error">{error}</div>}
        {busy && groups.length === 0 ? (
          <div className="project-onboarding-loading">
            <LoaderCircle className="is-spinning" size={20} /> Loading Agent
            Teams…
          </div>
        ) : (
          <div className="project-type-grid">
            {groups.map((group, index) => {
              const selected = selectedId === group.id;
              const recommended = recommendedId === group.id;
              const defaultAgent = group.agents.find(
                (agent) => agent.isDefault,
              );
              return (
                <button
                  className={`project-type-card${selected ? " is-selected" : ""}${recommended ? " is-recommended" : ""}${index === 0 && group.kind === "builtin" ? " is-featured" : ""}`}
                  type="button"
                  key={group.id}
                  onClick={() =>
                    setSelectedId((currentId) =>
                      currentId === group.id ? null : group.id,
                    )
                  }
                  aria-pressed={selected}
                >
                  <span className="project-type-icon">
                    {group.softwareDelivery ? (
                      <Code2 size={22} />
                    ) : (
                      <Users size={22} />
                    )}
                  </span>
                  <span className="project-type-copy">
                    <span className="project-type-title">
                      <strong>{group.name}</strong>
                      {recommended && (
                        <span className="recommended-badge">
                          <Sparkles size={11} /> Recommended
                        </span>
                      )}
                    </span>
                    <span>{group.description}</span>
                    <small>
                      Starts with: {defaultAgent?.name ?? "Not set"} ·{" "}
                      {group.agents.length} agents · {group.skills.length}{" "}
                      skills
                    </small>
                  </span>
                  <span className="project-type-check" aria-hidden="true">
                    {selected && <Check size={15} />}
                  </span>
                </button>
              );
            })}
            <button
              className="project-type-card create-card"
              type="button"
              onClick={() => setCreating(true)}
            >
              <span className="project-type-icon">
                <Plus size={22} />
              </span>
              <span className="project-type-copy">
                <strong>Create Agent Team</strong>
                <span>
                  Combine new or existing agents with the skills they should
                  share.
                </span>
                <small>Reusable for future projects</small>
              </span>
            </button>
          </div>
        )}

        <footer className="project-onboarding-actions">
          <button
            className="button project-onboarding-no-agents"
            type="button"
            onClick={() => void continueWithoutTeam()}
            disabled={busy}
          >
            <MessageCircle size={14} /> Continue with no agents
          </button>
          <button
            className="button button-primary"
            type="button"
            onClick={useSelectedGroup}
            disabled={!selectedId || busy}
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : (
              <Bot size={14} />
            )}{" "}
            Use selected team
          </button>
        </footer>
      </section>
    </main>
  );
}
