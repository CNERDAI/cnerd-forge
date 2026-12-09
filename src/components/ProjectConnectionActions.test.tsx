// @vitest-environment jsdom
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import {
  fireEvent,
  render,
  screen,
  waitFor,
  cleanup,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProjectConnectionActions } from "./ProjectConnectionActions";
import type { ConnectionRemovalPreview } from "../modules/core/project-assets";
import { backend } from "../modules/persistence/backend";
vi.mock("../modules/persistence/backend", () => ({
  backend: {
    previewProjectConnectionRemoval: vi.fn(),
    removeProjectConnection: vi.fn(),
  },
}));
const preview: ConnectionRemovalPreview = {
  projectId: "p1",
  kind: "agent",
  id: "a1",
  name: "Reviewer",
  connections: ["Agent: Reviewer"],
  files: [".codex/agents/reviewer.toml"],
  preserved: ["Global library originals and other projects"],
  filesToAdd: [],
  optionalAgentFiles: [],
  includeExistingAgentFiles: false,
  migrateLegacySkills: false,
  blockers: [],
  fingerprint: "verified-preview",
};
beforeAll(() => {
  HTMLDialogElement.prototype.showModal = function () {
    this.setAttribute("open", "");
  };
});
beforeEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.mocked(backend.previewProjectConnectionRemoval).mockResolvedValue(preview);
});
function setup() {
  const onRemoved = vi.fn();
  render(
    <ProjectConnectionActions
      projectId="p1"
      kind="agent"
      id="a1"
      name="Reviewer"
      disabled={false}
      onRemoved={onRemoved}
    >
      <button>Reviewer</button>
    </ProjectConnectionActions>,
  );
  return onRemoved;
}
describe("project connection actions", () => {
  it("previews right-click removal and only mutates after explicit confirmation", async () => {
    const onRemoved = setup();
    const user = userEvent.setup();
    fireEvent.contextMenu(screen.getByRole("button", { name: "Reviewer" }));
    await user.click(
      screen.getByRole("menuitem", { name: "Remove from project…" }),
    );
    expect(await screen.findByText(".codex/agents/reviewer.toml")).toBeTruthy();
    expect(
      screen.getByText("Global library originals and other projects"),
    ).toBeTruthy();
    expect(backend.removeProjectConnection).not.toHaveBeenCalled();
    vi.mocked(backend.removeProjectConnection).mockResolvedValue({
      id: "p1",
    } as never);
    await user.click(
      screen.getByRole("button", { name: "Remove from project" }),
    );
    await waitFor(() => expect(onRemoved).toHaveBeenCalledWith({ id: "p1" }));
    expect(backend.removeProjectConnection).toHaveBeenCalledWith(
      "p1",
      "agent",
      "a1",
      "Reviewer",
      "verified-preview",
      false,
    );
  });
  it("supports visible actions and cancel without changing the project", async () => {
    setup();
    const user = userEvent.setup();
    await user.click(
      screen.getByRole("button", { name: "Actions for Reviewer" }),
    );
    await user.click(screen.getByRole("menuitem"));
    await screen.findByText("Agent: Reviewer");
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(backend.removeProjectConnection).not.toHaveBeenCalled();
  });
  it("explains blockers and disables removal", async () => {
    vi.mocked(backend.previewProjectConnectionRemoval).mockResolvedValue({
      ...preview,
      blockers: ["End active project work before removing a connection."],
    });
    setup();
    const user = userEvent.setup();
    await user.click(
      screen.getByRole("button", { name: "Actions for Reviewer" }),
    );
    await user.click(screen.getByRole("menuitem"));
    await screen.findByRole("alert");
    expect(
      (
        screen.getByRole("button", {
          name: "Remove from project",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });
  it("keeps errors visible and requires refreshing a stale preview", async () => {
    setup();
    const user = userEvent.setup();
    vi.mocked(backend.removeProjectConnection).mockRejectedValue(
      "This removal preview is stale.",
    );
    await user.click(
      screen.getByRole("button", { name: "Actions for Reviewer" }),
    );
    await user.click(screen.getByRole("menuitem"));
    await screen.findByText("Agent: Reviewer");
    await user.click(
      screen.getByRole("button", { name: "Remove from project" }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Refresh preview" }),
    ).toBeTruthy();
  });
  it("explains when another enabled source will remain available", async () => {
    render(
      <ProjectConnectionActions
        projectId="p1"
        kind="skill"
        id="skill"
        name="Reviewer skill"
        disabled={false}
        onRemoved={vi.fn()}
        remainingSources={["/shared/skills/reviewer"]}
      >
        <button>Skill</button>
      </ProjectConnectionActions>,
    );
    const user = userEvent.setup();
    await user.click(
      screen.getByRole("button", { name: "Actions for Reviewer skill" }),
    );
    await user.click(screen.getByRole("menuitem"));
    expect(await screen.findByText("/shared/skills/reviewer")).toBeTruthy();
    expect(
      screen.getByText(
        "These sources can keep this skill available after its project connection is removed.",
      ),
    ).toBeTruthy();
  });
  it("refreshes the preview before including older associated agent files", async () => {
    const initial = {
      ...preview,
      kind: "team" as const,
      optionalAgentFiles: [".codex/agents/older.toml"],
    };
    vi.mocked(backend.previewProjectConnectionRemoval)
      .mockResolvedValueOnce(initial)
      .mockResolvedValue({
        ...initial,
        includeExistingAgentFiles: true,
        fingerprint: "expanded-preview",
      });
    render(
      <ProjectConnectionActions
        projectId="p1"
        kind="team"
        id="team"
        name="Team"
        disabled={false}
        onRemoved={vi.fn()}
      >
        <button>Team</button>
      </ProjectConnectionActions>,
    );
    const user = userEvent.setup();
    await user.click(screen.getByRole("button", { name: "Actions for Team" }));
    await user.click(screen.getByRole("menuitem"));
    await user.click(
      await screen.findByRole("checkbox", {
        name: "Include existing associated agent files",
      }),
    );
    await waitFor(() =>
      expect(backend.previewProjectConnectionRemoval).toHaveBeenLastCalledWith(
        "p1",
        "team",
        "team",
        "Team",
        true,
      ),
    );
    vi.mocked(backend.removeProjectConnection).mockResolvedValue({
      id: "p1",
    } as never);
    await user.click(
      screen.getByRole("button", { name: "Remove from project" }),
    );
    expect(backend.removeProjectConnection).toHaveBeenCalledWith(
      "p1",
      "team",
      "team",
      "Team",
      "expanded-preview",
      true,
    );
  });
});
