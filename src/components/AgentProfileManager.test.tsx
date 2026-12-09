// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AgentProfilesPanel } from "./AgentProfileManager";
import type { AgentProfile, DefinitionProposal } from "../modules/core/types";

const builder: AgentProfile = {
  id: "builder-profile",
  projectId: "project-1",
  role: "builder",
  kind: "builtin",
  state: "active",
  baseRole: "builder",
  name: "Builder",
  description: "Implement a bounded change.",
  baseInstructions:
    "Build only the approved change and preserve project safety.",
  additionalInstructions: "",
  instructions: "Build only the approved change and preserve project safety.",
  sandboxMode: "workspace-write",
  contextFileLimit: 8,
  contextTokenBudget: 24_000,
  runSeconds: 1_800,
  toolCallLimit: 50,
  isDefault: true,
  revision: 1,
  createdAt: "2026-08-25T00:00:00Z",
  updatedAt: "2026-08-25T00:00:00Z",
};

afterEach(cleanup);

describe("AgentProfilesPanel", () => {
  it("searches agents by name, role, and description", async () => {
    const user = userEvent.setup();
    const reviewer: AgentProfile = {
      ...builder,
      id: "reviewer-profile",
      role: "reviewer",
      baseRole: "reviewer",
      name: "Accessibility Reviewer",
      description: "Checks keyboard access and readable status feedback.",
      isDefault: false,
    };
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder, reviewer]}
        selectedProfileId={builder.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    await user.type(
      screen.getAllByRole("searchbox", { name: "Search agents" })[0],
      "keyboard",
    );

    expect(
      screen.getByRole("button", { name: /Accessibility Reviewer/ }),
    ).not.toBeNull();
    expect(screen.queryByRole("button", { name: /Builder/ })).toBeNull();
    expect(screen.getByText("1 of 2")).not.toBeNull();
  });

  it("creates a new agent with the current execution target and verifies the submitted draft", async () => {
    const user = userEvent.setup();
    const onCreate = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        selectedProfileId={builder.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={onCreate}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    await user.click(
      screen.getAllByRole("tab", { name: /CNERD Library 0/ })[1],
    );
    await user.click(screen.getByRole("button", { name: "New" }));
    expect(
      screen
        .getByRole("button", { name: "Create in Library" })
        .closest(".profile-editor-actions"),
    ).not.toBeNull();
    await user.type(screen.getByLabelText("Name"), "Release Verifier");
    await user.type(
      screen.getByLabelText("Profile instructions"),
      "Verify the release and report evidence.",
    );
    await user.click(screen.getByRole("button", { name: "Create in Library" }));

    await waitFor(() => expect(onCreate).toHaveBeenCalledTimes(1));
    expect(onCreate.mock.calls[0][0]).toMatchObject({
      name: "Release Verifier",
      instructions: "Verify the release and report evidence.",
      defaultExecutionTarget: {
        providerId: "codex",
        connectionId: "codex-cli",
      },
    });
  });

  it("shows central library agents and copies them into the open project", async () => {
    const user = userEvent.setup();
    const libraryAgent: AgentProfile = {
      ...builder,
      id: "library-agent",
      role: "custom:library-agent",
      kind: "custom",
      baseRole: null,
      name: "Release Guide",
      description: "Owns release readiness and final deployment checks.",
      baseInstructions: "Verify the release before it ships.",
      instructions: "Verify the release before it ships.",
      isDefault: false,
    };
    const onSetLink = vi.fn().mockResolvedValue(undefined);
    const onCopyToProject = vi.fn().mockResolvedValue(undefined);
    const onSelect = vi.fn();
    const { rerender } = render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        library={[{ profile: libraryAgent, linked: false }]}
        selectedProfileId={builder.id}
        busy={false}
        error={null}
        onSelect={onSelect}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onSetLink={onSetLink}
        onCopyToProject={onCopyToProject}
      />,
    );

    expect(
      screen.getAllByRole("tab", { name: /CNERD Library 1/ }),
    ).toHaveLength(2);
    await user.click(
      screen.getAllByRole("tab", { name: /CNERD Library 1/ })[1],
    );
    await user.click(
      screen.getByRole("button", {
        name: /Release Guide Not in Fixture/,
      }),
    );
    expect(onSelect).toHaveBeenCalledWith("library-agent");

    rerender(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        library={[{ profile: libraryAgent, linked: false }]}
        selectedProfileId={libraryAgent.id}
        busy={false}
        error={null}
        onSelect={onSelect}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onSetLink={onSetLink}
        onCopyToProject={onCopyToProject}
      />,
    );
    expect(
      screen.getByRole("heading", { name: "Release Guide" }),
    ).not.toBeNull();
    expect(
      screen.getByText("Owns release readiness and final deployment checks."),
    ).not.toBeNull();
    expect(screen.getAllByText("Not in Fixture")).toHaveLength(2);
    expect(
      (screen.getByLabelText("Profile instructions") as HTMLTextAreaElement)
        .value,
    ).toBe("Verify the release before it ships.");

    const copyButtons = screen.getAllByRole("button", { name: "Add copy" });
    await user.click(copyButtons[copyButtons.length - 1]);
    expect(onCopyToProject).toHaveBeenCalledWith("library-agent", false);
    expect(onSetLink).not.toHaveBeenCalled();
  });

  it("materializes an existing live link only when Make portable is chosen", async () => {
    const user = userEvent.setup();
    const libraryAgent: AgentProfile = {
      ...builder,
      id: "linked-library-agent",
      role: "custom:linked-library-agent",
      kind: "custom",
      baseRole: null,
      name: "Legacy Release Guide",
      isDefault: false,
    };
    const onMaterialize = vi.fn().mockResolvedValue(undefined);
    const onCopyToProject = vi.fn().mockResolvedValue(undefined);

    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        library={[
          {
            profile: libraryAgent,
            linked: true,
            projectState: "linked",
          },
        ]}
        selectedProfileId={libraryAgent.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onCopyToProject={onCopyToProject}
        onMaterialize={onMaterialize}
      />,
    );

    expect(screen.getAllByText("Live link in Fixture")).toHaveLength(2);
    const actions = screen.getAllByRole("button", { name: "Make portable" });
    await user.click(actions[actions.length - 1]);
    expect(onMaterialize).toHaveBeenCalledWith(libraryAgent.id);
    expect(onCopyToProject).not.toHaveBeenCalled();
  });

  it("shows project-file agents as authoritative read-only profiles", () => {
    const projectAgent: AgentProfile = {
      ...builder,
      id: "project-file:.codex/agents/release-guide.toml",
      role: "project:.codex/agents/release-guide.toml",
      kind: "project-file",
      baseRole: null,
      name: "Project Release Guide",
      instructions: "Read this provider file at launch.",
      baseInstructions: "Read this provider file at launch.",
      isDefault: false,
    };

    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder, projectAgent]}
        selectedProfileId={projectAgent.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(screen.getAllByText("Portable project agent")).toHaveLength(2);
    expect(screen.getByText(/re-read before every launch/)).toBeTruthy();
    expect(
      (
        screen
          .getByLabelText("Profile instructions")
          .closest("fieldset") as HTMLFieldSetElement
      ).disabled,
    ).toBe(true);
    expect(
      screen.queryByRole("button", { name: "Save project profile" }),
    ).toBeNull();
  });

  it("asks what a new agent should do and auto-fills its identity and instructions", async () => {
    const user = userEvent.setup();
    const proposal: DefinitionProposal = {
      id: "proposal-1",
      projectId: "project-1",
      targetKind: "session-profile",
      targetId: null,
      baseRevision: null,
      draftFingerprint: "draft",
      proposedName: "Construction Estimator",
      proposedDescription:
        "A traceable construction estimating specialist for plan review, takeoffs, and pricing validation.",
      proposedInstructions:
        "You are a construction estimating specialist. Verify scope, assumptions, quantities, and pricing evidence before delivering an estimate.",
      rationale: "Specialized around traceable estimating workflows.",
      runId: "run-12345678",
      state: "proposed",
      createdAt: "2026-08-25T00:00:00Z",
      updatedAt: "2026-08-25T00:00:00Z",
    };
    const onRequestAiProposal = vi.fn().mockResolvedValue(proposal);
    const onSetProposalState = vi.fn().mockResolvedValue(undefined);

    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        selectedProfileId={builder.id}
        busy={false}
        runtimeBusy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onRequestAiProposal={onRequestAiProposal}
        onSetProposalState={onSetProposalState}
      />,
    );

    await user.click(
      screen.getAllByRole("tab", { name: /CNERD Library 0/ })[1],
    );
    await user.click(screen.getByRole("button", { name: "New" }));
    const askCodexButton = screen.getByRole("button", { name: "Ask Codex" });
    expect(askCodexButton.closest(".profile-editor-heading")).not.toBeNull();
    expect(askCodexButton.getAttribute("aria-expanded")).toBe("false");
    expect(askCodexButton.getAttribute("aria-controls")).toBe(
      "profile-ai-request",
    );
    await user.click(askCodexButton);
    expect(askCodexButton.getAttribute("aria-expanded")).toBe("true");
    const initialBrief = screen.getByLabelText(
      "What do you want the agent to do?",
    );
    expect(
      initialBrief.closest(".profile-ai-request")?.nextElementSibling,
    ).toBe(screen.getByRole("group", { name: "Identity and instructions" }));
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(document.activeElement).toBe(askCodexButton);
    expect(askCodexButton.getAttribute("aria-expanded")).toBe("false");

    await user.click(askCodexButton);
    const brief = screen.getByLabelText("What do you want the agent to do?");
    await user.type(brief, "Estimate construction projects from plans.");
    await user.click(
      screen.getByRole("button", { name: "Create agent draft" }),
    );

    await waitFor(() =>
      expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe(
        proposal.proposedName,
      ),
    );
    expect((screen.getByLabelText("Identity") as HTMLInputElement).value).toBe(
      proposal.proposedDescription,
    );
    expect(
      (screen.getByLabelText("Profile instructions") as HTMLTextAreaElement)
        .value,
    ).toBe(proposal.proposedInstructions);
    expect(onRequestAiProposal).toHaveBeenCalledWith(
      null,
      expect.any(Object),
      "Estimate construction projects from plans.",
      expect.any(String),
    );
    expect(onSetProposalState).toHaveBeenCalledWith("proposal-1", "used");
    expect(
      screen.getByText(
        /Codex filled the agent identity and detailed instructions/,
      ),
    ).not.toBeNull();
  });

  it("keeps the protected contract separate and saves only editable customization", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        selectedProfileId={builder.id}
        busy={false}
        runtimeBusy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={onSave}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    expect(screen.getByText("Built-in agent instructions")).not.toBeNull();
    expect(screen.getByText("Sent to every session")).not.toBeNull();
    expect(
      screen.getByText(/complete protected foundation for the agent/),
    ).not.toBeNull();
    expect(screen.getByText(builder.baseInstructions)).not.toBeNull();
    const instructions = screen.getByLabelText(
      "Additional project instructions",
    );
    await user.type(instructions, "Run focused accessibility checks.");
    await user.click(
      screen.getByRole("button", { name: "Save project profile" }),
    );

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    expect(onSave.mock.calls[0][0]).toBe(builder.id);
    expect(onSave.mock.calls[0][1].additionalInstructions).toBe(
      "Run focused accessibility checks.",
    );
    expect(screen.getByText("Project profile changes saved.")).not.toBeNull();
  });

  it("prevents archiving the project default and explains active-run AI guards", () => {
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[
          { ...builder, kind: "custom", role: "custom:one", baseRole: null },
        ]}
        selectedProfileId={builder.id}
        busy={false}
        runtimeBusy
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onRequestAiProposal={vi.fn()}
      />,
    );

    const archive = screen.getByRole("button", {
      name: "Archive",
    }) as HTMLButtonElement;
    const ai = screen.getByRole("button", {
      name: "Help me edit",
    }) as HTMLButtonElement;
    expect(archive.disabled).toBe(true);
    expect(ai.disabled).toBe(true);
    expect(ai.title).toBe("Finish or cancel the active run first");
  });

  it("duplicates an agent from its right-click menu", async () => {
    const user = userEvent.setup();
    const onCreate = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        selectedProfileId={builder.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={onCreate}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    fireEvent.contextMenu(screen.getByRole("button", { name: /Builder/ }), {
      clientX: 100,
      clientY: 140,
    });
    const unlinkAction = screen.getByRole("menuitem", {
      name: "Unlink from project",
    }) as HTMLButtonElement;
    expect(unlinkAction.disabled).toBe(true);

    await user.click(screen.getByRole("menuitem", { name: "Duplicate agent" }));
    await waitFor(() => expect(onCreate).toHaveBeenCalledTimes(1));
    expect(onCreate.mock.calls[0][0]).toMatchObject({
      name: "Builder Copy",
      description: builder.description,
      instructions: builder.instructions,
      additionalInstructions: "",
    });
  });

  it("exposes and confirms permanent deletion of a custom agent", async () => {
    const user = userEvent.setup();
    const custom: AgentProfile = {
      ...builder,
      id: "custom-profile",
      role: "custom:profile",
      kind: "custom",
      baseRole: null,
      name: "Accessibility Guide",
      isDefault: false,
    };
    const onDelete = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder, custom]}
        library={[{ profile: custom, linked: true }]}
        selectedProfileId={custom.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={onDelete}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Delete agent…" }));
    expect(
      screen.getByText(/GitHub is not changed automatically/, {
        selector: "span",
      }),
    ).not.toBeNull();
    await user.click(
      screen.getByRole("button", { name: "Delete permanently" }),
    );

    await waitFor(() => expect(onDelete).toHaveBeenCalledWith(custom.id));
  });

  it("unlinks a project profile without deleting its library master", async () => {
    const user = userEvent.setup();
    const custom: AgentProfile = {
      ...builder,
      id: "custom-profile",
      role: "custom:profile",
      kind: "custom",
      baseRole: null,
      name: "Release Guide",
      isDefault: false,
    };
    const onSetLink = vi.fn().mockResolvedValue(undefined);
    const onDelete = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder, custom]}
        library={[{ profile: custom, linked: true }]}
        selectedProfileId={custom.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={vi.fn().mockResolvedValue(true)}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={onDelete}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onSetLink={onSetLink}
      />,
    );

    await user.click(screen.getAllByRole("tab", { name: /Project 2/ })[1]);
    fireEvent.contextMenu(
      screen.getByRole("button", {
        name: /Release Guide Linked library master/,
      }),
      { clientX: 100, clientY: 180 },
    );
    expect(
      screen.queryByRole("menuitem", {
        name: "Delete from CNERD Library…",
      }),
    ).toBeNull();
    await user.click(
      screen.getByRole("menuitem", { name: "Unlink from project" }),
    );

    await waitFor(() =>
      expect(onSetLink).toHaveBeenCalledWith(custom.id, false),
    );
    expect(onDelete).not.toHaveBeenCalled();
  });

  it("discards unsaved library edits without changing the master", async () => {
    const user = userEvent.setup();
    const libraryAgent: AgentProfile = {
      ...builder,
      id: "library-agent",
      role: "custom:library-agent",
      kind: "custom",
      baseRole: null,
      name: "Release Guide",
      instructions: "Verify releases before they ship.",
      baseInstructions: "Verify releases before they ship.",
      isDefault: false,
    };
    const onSave = vi.fn().mockResolvedValue(true);
    render(
      <AgentProfilesPanel
        embedded
        projectName="Fixture"
        profiles={[builder]}
        library={[{ profile: libraryAgent, linked: false }]}
        selectedProfileId={libraryAgent.id}
        busy={false}
        error={null}
        onSelect={vi.fn()}
        onSave={onSave}
        onCreate={vi.fn().mockResolvedValue(true)}
        onReset={vi.fn().mockResolvedValue(undefined)}
        onSetState={vi.fn().mockResolvedValue(undefined)}
        onDelete={vi.fn().mockResolvedValue(true)}
        onSetDefault={vi.fn().mockResolvedValue(undefined)}
        onSetLink={vi.fn().mockResolvedValue(undefined)}
      />,
    );

    const instructions = screen.getByLabelText(
      "Profile instructions",
    ) as HTMLTextAreaElement;
    await user.type(instructions, " Changed draft.");
    expect(
      screen.getByRole("button", { name: "Save to CNERD Library" }),
    ).not.toBeNull();
    await user.click(screen.getByRole("button", { name: "Discard changes" }));

    expect(instructions.value).toBe("Verify releases before they ship.");
    expect(onSave).not.toHaveBeenCalled();
  });
});
