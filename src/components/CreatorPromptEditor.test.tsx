// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CreatorPromptEditor } from "./ProjectSetupDialog";

afterEach(cleanup);

describe("CreatorPromptEditor", () => {
  it("saves a project-specific prompt and requires confirmation before restoring the default", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn().mockResolvedValue(undefined);
    const onReset = vi.fn().mockResolvedValue(undefined);
    render(
      <CreatorPromptEditor
        kind="agent"
        prompt="Built-in agent architect prompt"
        busy={false}
        error={null}
        onSave={onSave}
        onReset={onReset}
      />,
    );

    const editor = screen.getByLabelText(
      "Agent Creator Master Prompt instructions",
    ) as HTMLTextAreaElement;
    expect(
      screen.getByText(/backend Agent Architect reference Codex uses/),
    ).not.toBeNull();
    expect(screen.getByText(/does not change existing agents/)).not.toBeNull();
    await user.clear(editor);
    await user.type(editor, "Project-specific agent architect prompt");
    await user.click(screen.getByRole("button", { name: "Save prompt" }));

    await waitFor(() =>
      expect(onSave).toHaveBeenCalledWith(
        "agent",
        "Project-specific agent architect prompt",
      ),
    );
    expect(
      screen.getByText("Agent Creator Master Prompt saved for this project."),
    ).not.toBeNull();

    await user.click(screen.getByRole("button", { name: "Restore default" }));
    expect(
      screen.getByText(
        "Replace this project override with the built-in default?",
      ),
    ).not.toBeNull();
    await user.click(screen.getByRole("button", { name: "Restore default" }));
    await waitFor(() => expect(onReset).toHaveBeenCalledWith("agent"));
  });

  it("asks Codex for a master prompt proposal without overwriting the draft", async () => {
    const user = userEvent.setup();
    const onRequestAiProposal = vi.fn(
      async (
        _draft: string,
        _changeRequest: string,
        draftFingerprint: string,
      ) => ({
        id: "proposal-1",
        projectId: "project-1",
        targetKind: "creator-prompt",
        targetId: "agent",
        baseRevision: null,
        draftFingerprint,
        proposedName: "Agent Creator Master Prompt",
        proposedDescription: "Improved master prompt",
        proposedInstructions: "Improved agent architect prompt",
        rationale: "Strengthens verification guidance.",
        runId: "run-12345678",
        state: "proposed",
        createdAt: "2026-08-28T00:00:00Z",
        updatedAt: "2026-08-28T00:00:00Z",
      }),
    );
    const onSetProposalState = vi.fn().mockResolvedValue(undefined);
    render(
      <CreatorPromptEditor
        kind="agent"
        prompt="Built-in agent architect prompt"
        busy={false}
        error={null}
        onSave={vi.fn()}
        onReset={vi.fn()}
        onRequestAiProposal={onRequestAiProposal}
        onSetProposalState={onSetProposalState}
      />,
    );

    const editor = screen.getByLabelText(
      "Agent Creator Master Prompt instructions",
    ) as HTMLTextAreaElement;
    await user.click(screen.getByRole("button", { name: "Ask Codex" }));
    await user.type(
      screen.getByLabelText(
        "What should Codex improve about this master prompt?",
      ),
      "Add stronger verification guidance",
    );
    await user.click(screen.getByRole("button", { name: "Generate proposal" }));

    await waitFor(() => expect(onRequestAiProposal).toHaveBeenCalledOnce());
    expect(editor.value).toBe("Built-in agent architect prompt");
    expect(
      screen.getByText("Strengthens verification guidance."),
    ).not.toBeNull();

    await user.click(screen.getByRole("button", { name: "Use proposal" }));
    await waitFor(() =>
      expect(editor.value).toBe("Improved agent architect prompt"),
    );
    expect(onSetProposalState).toHaveBeenCalledWith("proposal-1", "used");
  });

  it("saves a Product Review Document Creator project override", async () => {
    const user = userEvent.setup();
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(
      <CreatorPromptEditor
        kind="product-review"
        prompt="Built-in Product Review Document prompt"
        busy={false}
        error={null}
        onSave={onSave}
        onReset={vi.fn()}
      />,
    );

    expect(
      screen.getByText(/bounded, testable Product Review Document/),
    ).not.toBeNull();
    const editor = screen.getByLabelText(
      "Product Review Document Creator Master Prompt instructions",
    );
    await user.clear(editor);
    await user.type(editor, "Project-specific PRD handoff prompt");
    await user.click(screen.getByRole("button", { name: "Save prompt" }));

    await waitFor(() =>
      expect(onSave).toHaveBeenCalledWith(
        "product-review",
        "Project-specific PRD handoff prompt",
      ),
    );
  });
});
