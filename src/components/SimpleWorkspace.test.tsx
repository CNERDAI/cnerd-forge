// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { createRef } from "react";
import type { ManagerView } from "../modules/core/workspace-mode";
import type { NavigationGuard } from "../modules/core/navigation-guard";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ confirm: vi.fn() }));
vi.mock("./SimpleProject", () => ({ SimpleProject: () => null }));

import { SimpleWorkspace } from "./SimpleWorkspace";

const agents = [
  ["agent-1", "Documentation reviewer", "Review guide changes"],
  ["agent-2", "Release captain", "Prepare release notes"],
  ["agent-3", "Test author", "Write focused unit tests"],
].map(([id, name, description]) => ({
  id,
  name,
  description,
  instructions: `${name} instructions`,
  state: "active",
  revision: 1,
}));

const library = {
  agents,
  skills: [
    {
      masterId: "skill-1",
      name: "changelog",
      description: "Write changelog entries",
      bundleFiles: [{ path: "SKILL.md" }],
    },
  ],
  teams: [
    {
      id: "team-1",
      name: "Docs crew",
      description: "Keeps documentation current",
      kind: "builtin",
      revision: 1,
      agents: [
        {
          sourceKind: "library",
          sourceId: "agent-1",
          isDefault: true,
          name: "Documentation reviewer",
        },
      ],
      skills: [{ skillId: "catalog-1", name: "Changelog" }],
    },
  ],
  teamSkillCatalog: [
    { id: "catalog-1", name: "changelog", displayName: "Changelog" },
    { id: "catalog-2", name: "lint", displayName: "Lint fixer" },
  ].map((skill) => ({ ...skill, state: "active" })),
};

type Handler = (args: Record<string, unknown>) => unknown;
let handlers: Record<string, Handler> = {};

beforeEach(() => {
  handlers = {};
  invoke.mockReset();
  invoke.mockImplementation(
    async (name: string, args: Record<string, unknown> = {}) => {
      if (handlers[name]) return handlers[name](args);
      if (name === "list_master_library") return library;
      if (name === "get_master_skill")
        return { contents: "---\nname: changelog\n---\n", fingerprint: "f1" };
      if (name === "list_forge_models")
        return [
          { id: "fast-model", displayName: "Fast model", isDefault: false },
          { id: "main-model", displayName: "Main model", isDefault: true },
        ];
      throw new Error(`Unexpected invoke ${name}`);
    },
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function renderView(view: ManagerView) {
  render(
    <SimpleWorkspace
      view={view}
      project={null}
      guard={createRef<NavigationGuard<ManagerView>>()}
      onAddProject={() => undefined}
      onChanged={() => undefined}
    />,
  );
}

function precedes(first: Element, second: Element) {
  return Boolean(
    first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING,
  );
}

it("shows a filterable card grid until a master is opened, then two panes", async () => {
  renderView("agents");
  await screen.findByRole("button", { name: "New agent" });
  expect(screen.getByText(/reusable assistant/)).toBeTruthy();
  const masters = screen.getByRole("region", { name: "Your agents" });
  expect(masters.querySelector(".simple-card-grid")).toBeTruthy();
  expect(screen.getByText("3 agents")).toBeTruthy();
  expect(screen.queryByRole("region", { name: "New agent" })).toBeNull();

  fireEvent.change(screen.getByLabelText("Filter agents"), {
    target: { value: "release" },
  });
  expect(
    within(masters).getAllByRole("button", { pressed: false }),
  ).toHaveLength(1);
  expect(screen.getByText("1 of 3 agents")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Filter agents"), {
    target: { value: "nothing like this" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
  expect(screen.getByText("3 agents")).toBeTruthy();

  fireEvent.click(
    within(masters).getByRole("button", { name: /Release captain/ }),
  );
  const editor = await screen.findByRole("region", { name: "Release captain" });
  expect(masters.querySelector(".simple-card-grid")).toBeNull();
  expect(masters.querySelector(".simple-master-list")).toBeTruthy();
  expect(
    within(masters).getByRole("button", { name: /Release captain/ }),
  ).toHaveProperty("ariaPressed", "true");
  // The same filter still narrows the compact list beside the editor.
  fireEvent.change(screen.getByLabelText("Filter agents"), {
    target: { value: "test" },
  });
  expect(within(masters).getAllByRole("listitem")).toHaveLength(1);
  fireEvent.click(within(editor).getByRole("button", { name: "Close editor" }));
  expect(masters.querySelector(".simple-card-grid")).toBeTruthy();
});

it("orders the agent editor as name, description, details, model review, then instructions", async () => {
  renderView("agents");
  fireEvent.click(
    await screen.findByRole("button", { name: /Documentation reviewer/ }),
  );
  const editor = await screen.findByRole("region", {
    name: "Documentation reviewer",
  });
  const order = [
    within(editor).getByLabelText("Name"),
    within(editor).getByLabelText("Description"),
    within(editor).getByText("Details"),
    within(editor).getByText("Model review"),
    within(editor).getByLabelText("Instructions"),
  ];
  order.slice(1).forEach((element, index) => {
    expect(precedes(order[index], element)).toBe(true);
  });
  // Actions sit in the pinned footer, outside the scrolling body.
  const save = within(editor).getByRole("button", { name: "Save changes" });
  expect(save.closest(".simple-editor-footer")).toBeTruthy();
  expect(save.closest(".simple-editor-body")).toBeNull();
});

it("orders the skill editor as name, model review, then SKILL.md", async () => {
  renderView("library");
  fireEvent.click(await screen.findByRole("button", { name: /changelog/ }));
  const editor = await screen.findByRole("region", { name: "changelog" });
  const skillFile = within(editor).getByLabelText("SKILL.md");
  await vi.waitFor(() =>
    expect((skillFile as HTMLTextAreaElement).value).toContain("name:"),
  );
  const order = [
    within(editor).getByLabelText("Name"),
    within(editor).getByText("Model review"),
    skillFile,
  ];
  expect(precedes(order[0], order[1])).toBe(true);
  expect(precedes(order[1], order[2])).toBe(true);
});

it("expands and collapses a large text box from the keyboard-reachable toggle", async () => {
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  const toggle = screen.getByRole("button", { name: "Expand Instructions" });
  expect(toggle.getAttribute("aria-expanded")).toBe("false");
  expect(toggle.getAttribute("aria-controls")).toBe(
    screen.getByLabelText("Instructions").id,
  );
  fireEvent.click(toggle);
  const collapse = screen.getByRole("button", {
    name: "Collapse Instructions",
  });
  expect(collapse.getAttribute("aria-expanded")).toBe("true");
  expect(collapse.closest(".simple-textarea.is-expanded")).toBeTruthy();
  fireEvent.click(collapse);
  expect(
    screen
      .getByRole("button", { name: "Expand Instructions" })
      .closest(".is-expanded"),
  ).toBeNull();
});

it("puts the default agent first and filters team choices by text or selection", async () => {
  renderView("groups");
  fireEvent.click(await screen.findByRole("button", { name: "New team" }));
  const teamAgents = screen.getByRole("group", { name: "Team agents" });
  const teamSkills = screen.getByRole("group", { name: "Team skills" });
  expect(within(teamAgents).getByText("0 of 3 selected")).toBeTruthy();
  fireEvent.click(
    within(teamAgents).getByRole("checkbox", { name: "Release captain" }),
  );
  const defaultAgent = within(teamAgents).getByLabelText("Default agent");
  expect(
    precedes(
      defaultAgent,
      within(teamAgents).getByRole("checkbox", {
        name: "Documentation reviewer",
      }),
    ),
  ).toBe(true);
  expect(within(teamAgents).getByText("1 of 3 selected")).toBeTruthy();
  expect(
    within(teamAgents)
      .getByRole("checkbox", { name: "Release captain" })
      .closest(".simple-tile.is-selected"),
  ).toBeTruthy();

  fireEvent.click(
    within(teamAgents).getByRole("checkbox", { name: "Show selected only" }),
  );
  expect(
    within(teamAgents)
      .getAllByRole("checkbox")
      .map((box) => box.closest("label")?.textContent),
  ).toEqual(["Show selected only", "Release captain"]);

  fireEvent.change(within(teamSkills).getByLabelText("Filter team skills"), {
    target: { value: "lint" },
  });
  expect(
    within(teamSkills).getByRole("checkbox", { name: "Lint fixer" }),
  ).toBeTruthy();
  expect(
    within(teamSkills).queryByRole("checkbox", { name: "Changelog" }),
  ).toBeNull();
});

it("renders a built-in team read-only with its members shown", async () => {
  renderView("groups");
  fireEvent.click(await screen.findByRole("button", { name: /Docs crew/ }));
  const teamAgents = await screen.findByRole("group", { name: "Team agents" });
  const member = within(teamAgents).getByRole("checkbox", {
    name: "Documentation reviewer",
  }) as HTMLInputElement;
  expect(member.checked).toBe(true);
  expect(member.disabled).toBe(true);
  expect(
    (within(teamAgents).getByLabelText("Default agent") as HTMLSelectElement)
      .disabled,
  ).toBe(true);
  // Only members show at first; the filter controls stay usable.
  expect(
    within(teamAgents).queryByRole("checkbox", { name: "Release captain" }),
  ).toBeNull();
  fireEvent.click(
    within(teamAgents).getByRole("checkbox", { name: "Show selected only" }),
  );
  expect(
    within(teamAgents).getByRole("checkbox", { name: "Release captain" }),
  ).toHaveProperty("disabled", true);
  expect(screen.queryByRole("button", { name: "Save changes" })).toBeNull();
  // A built-in team offers no AI drafting.
  expect(screen.queryByLabelText("Describe the team you want")).toBeNull();
});

function value(label: string) {
  return (screen.getByLabelText(label) as HTMLInputElement).value;
}

function deferred<T>() {
  let resolve: (value: T) => void = () => undefined;
  let reject: (cause: unknown) => void = () => undefined;
  const promise = new Promise<T>((done, fail) => {
    resolve = done;
    reject = fail;
  });
  return { promise, resolve, reject };
}

function callsTo(name: string) {
  return invoke.mock.calls
    .filter(([called]) => called === name)
    .map(([, args]) => args as Record<string, unknown>);
}

const agentProposal = {
  name: "Security reviewer",
  description: "Finds security risks in pull requests.",
  instructions: "Review each change for security risks.",
  rationale: "Kept it read-only so it only advises.",
};

it("builds a new agent from a description with the chosen model and undoes it", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  handlers.draft_forge_definition = () => agentProposal;
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  const brief = screen.getByLabelText("Describe the agent you want");
  // The describe panel comes before the form.
  expect(precedes(brief, screen.getByLabelText("Name"))).toBe(true);
  const model = (await screen.findByLabelText(
    "Model to help",
  )) as HTMLSelectElement;
  expect(model.value).toBe("main-model");
  fireEvent.change(model, { target: { value: "fast-model" } });
  fireEvent.change(screen.getByLabelText("Name"), {
    target: { value: "My draft" },
  });
  fireEvent.change(brief, { target: { value: "Review PRs for security" } });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  expect(window.confirm).toHaveBeenCalledOnce();

  await screen.findByText("Why it was written this way");
  expect(callsTo("draft_forge_definition")).toEqual([
    { kind: "agent", brief: "Review PRs for security", model: "fast-model" },
  ]);
  expect(value("Name")).toBe(agentProposal.name);
  expect(value("Description")).toBe(agentProposal.description);
  expect(value("Instructions")).toBe(agentProposal.instructions);
  expect(screen.getByText(agentProposal.rationale)).toBeTruthy();
  await waitFor(() =>
    expect(document.activeElement).toBe(screen.getByLabelText("Name")),
  );
  expect(
    (screen.getByRole("button", { name: "Create agent" }) as HTMLButtonElement)
      .disabled,
  ).toBe(false);

  fireEvent.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(value("Name")).toBe("My draft"));
  expect(value("Instructions")).toBe("");
  expect(screen.queryByText("Why it was written this way")).toBeNull();
});

it("builds with the default model when the model list cannot load", async () => {
  handlers.list_forge_models = () => {
    throw new Error("offline");
  };
  handlers.draft_forge_definition = () => agentProposal;
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  await screen.findByText(/Forge will use your default model/);
  expect(screen.queryByLabelText("Model to help")).toBeNull();
  fireEvent.change(screen.getByLabelText("Describe the agent you want"), {
    target: { value: "Review PRs" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  await screen.findByText("Why it was written this way");
  const [args] = callsTo("draft_forge_definition");
  expect(args.model).toBeUndefined();
  expect(args.brief).toBe("Review PRs");
});

it("builds a new skill with a valid name and complete SKILL.md", async () => {
  const skillFile =
    "---\nname: release-notes\ndescription: Write release notes.\n---\nSteps.";
  handlers.draft_forge_definition = () => ({
    name: "release-notes",
    description: "Write release notes.",
    instructions: skillFile,
    rationale: "Grouped by change type.",
  });
  renderView("library");
  fireEvent.click(await screen.findByRole("button", { name: "New skill" }));
  await screen.findByLabelText("Model to help");
  fireEvent.change(screen.getByLabelText("Describe the skill you want"), {
    target: { value: "Release notes" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  await screen.findByText("Grouped by change type.");
  expect(callsTo("draft_forge_definition")[0]).toMatchObject({
    kind: "skill",
    model: "main-model",
  });
  expect(value("Name")).toBe("release-notes");
  expect(value("SKILL.md")).toBe(skillFile);
  expect(screen.getByText("This name works.")).toBeTruthy();
});

it("builds a team from library members, sets the default and names missing roles", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  handlers.draft_forge_team = () => ({
    name: "Release crew",
    description: "Ships releases.",
    agents: [
      { sourceKind: "library", sourceId: "agent-2", isDefault: false },
      { sourceKind: "library", sourceId: "agent-3", isDefault: false },
    ],
    defaultAgentId: "agent-3",
    skillIds: ["catalog-1"],
    rationale: "Release captain plus a tester.",
    missingRoles: ["Accessibility specialist", "Translator"],
  });
  renderView("groups");
  fireEvent.click(await screen.findByRole("button", { name: "New team" }));
  await screen.findByLabelText("Model to help");
  fireEvent.change(screen.getByLabelText("Describe the team you want"), {
    target: { value: "Ship releases" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  await screen.findByText("Release captain plus a tester.");
  expect(callsTo("draft_forge_team")).toEqual([
    { brief: "Ship releases", model: "main-model" },
  ]);
  expect(value("Name")).toBe("Release crew");
  expect(value("Description")).toBe("Ships releases.");
  const teamAgents = screen.getByRole("group", { name: "Team agents" });
  const checked = (name: string) =>
    (within(teamAgents).getByRole("checkbox", { name }) as HTMLInputElement)
      .checked;
  expect(checked("Release captain")).toBe(true);
  expect(checked("Test author")).toBe(true);
  expect(checked("Documentation reviewer")).toBe(false);
  expect(
    (within(teamAgents).getByLabelText("Default agent") as HTMLSelectElement)
      .value,
  ).toBe("agent-3");
  expect(
    (
      within(screen.getByRole("group", { name: "Team skills" })).getByRole(
        "checkbox",
        { name: "Changelog" },
      ) as HTMLInputElement
    ).checked,
  ).toBe(true);
  const note = screen.getByRole("note");
  expect(note.textContent).toContain("No agent in your library covers:");
  expect(note.textContent).toContain("Accessibility specialist, Translator");
  expect(note.textContent).toContain("Agents tab");

  fireEvent.click(screen.getByRole("button", { name: "Undo" }));
  await waitFor(() => expect(value("Name")).toBe(""));
  expect(checked("Release captain")).toBe(false);
  expect(screen.queryByRole("note")).toBeNull();
});

it("suggests a rewrite from the current unsaved text and applies it only to the editor", async () => {
  handlers.revise_forge_definition = () => ({
    text: "Stricter instructions.",
    rationale: "Asks for sources.",
  });
  renderView("agents");
  fireEvent.click(
    await screen.findByRole("button", { name: /Documentation reviewer/ }),
  );
  await screen.findByRole("region", { name: "Documentation reviewer" });
  fireEvent.change(screen.getByLabelText("Instructions"), {
    target: { value: "Unsaved instructions" },
  });
  const helpButton = screen.getByRole("button", {
    name: "Help me write Instructions",
  });
  fireEvent.click(helpButton);
  expect(helpButton.getAttribute("aria-expanded")).toBe("true");
  const panel = screen.getByRole("region", {
    name: "Help me write Instructions",
  });
  await within(panel).findByLabelText("Model to help");
  fireEvent.change(
    within(panel).getByLabelText("What should change in Instructions?"),
    { target: { value: "Cite sources" } },
  );
  fireEvent.click(
    within(panel).getByRole("button", { name: "Suggest a rewrite" }),
  );
  await within(panel).findByText("Asks for sources.");
  expect(callsTo("revise_forge_definition")).toEqual([
    {
      kind: "agent",
      field: "instructions",
      current: {
        name: "Documentation reviewer",
        description: "Review guide changes",
        instructions: "Unsaved instructions",
      },
      request: "Cite sources",
      model: "main-model",
    },
  ]);
  expect(value("Instructions")).toBe("Unsaved instructions");

  // Discard leaves the field alone.
  fireEvent.click(within(panel).getByRole("button", { name: "Discard" }));
  expect(value("Instructions")).toBe("Unsaved instructions");
  expect(within(panel).queryByText("Asks for sources.")).toBeNull();

  fireEvent.click(
    within(panel).getByRole("button", { name: "Suggest a rewrite" }),
  );
  fireEvent.click(
    await within(panel).findByRole("button", { name: "Apply to editor" }),
  );
  expect(value("Instructions")).toBe("Stricter instructions.");
  expect(
    screen.queryByRole("region", { name: "Help me write Instructions" }),
  ).toBeNull();
  expect(
    (screen.getByRole("button", { name: "Save changes" }) as HTMLButtonElement)
      .disabled,
  ).toBe(false);
  expect(callsTo("save_master_agent")).toHaveLength(0);
});

it("asks for a skill name before suggesting a SKILL.md rewrite", async () => {
  renderView("library");
  fireEvent.click(await screen.findByRole("button", { name: "New skill" }));
  fireEvent.click(
    screen.getByRole("button", { name: "Help me write SKILL.md" }),
  );
  const panel = screen.getByRole("region", { name: "Help me write SKILL.md" });
  fireEvent.change(
    within(panel).getByLabelText("What should change in SKILL.md?"),
    { target: { value: "Add examples" } },
  );
  expect(
    (
      within(panel).getByRole("button", {
        name: "Suggest a rewrite",
      }) as HTMLButtonElement
    ).disabled,
  ).toBe(true);
  expect(within(panel).getByText(/Add a skill name first/)).toBeTruthy();
});

it("shows a failed build and keeps the form usable", async () => {
  handlers.draft_forge_definition = () => {
    throw new Error("The model is not available.");
  };
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  fireEvent.change(screen.getByLabelText("Describe the agent you want"), {
    target: { value: "Review PRs" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  expect((await screen.findByRole("alert")).textContent).toContain(
    "The model is not available.",
  );
  const name = screen.getByLabelText("Name") as HTMLInputElement;
  expect(name.disabled).toBe(false);
  fireEvent.change(name, { target: { value: "By hand" } });
  expect(name.value).toBe("By hand");
  expect(value("Describe the agent you want")).toBe("Review PRs");
});

it("locks the form while building and ignores a reply after the editor closes", async () => {
  const pending = deferred<typeof agentProposal>();
  handlers.draft_forge_definition = () => pending.promise;
  const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  fireEvent.change(screen.getByLabelText("Describe the agent you want"), {
    target: { value: "Review PRs" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Build it for me" }));
  await screen.findByText(/This can take up to two minutes/);
  expect(screen.getByLabelText("Name").matches(":disabled")).toBe(true);
  expect(
    (
      screen.getByLabelText(
        "Describe the agent you want",
      ) as HTMLTextAreaElement
    ).disabled,
  ).toBe(true);

  fireEvent.click(screen.getByRole("button", { name: "Close editor" }));
  expect(confirm).toHaveBeenCalledWith(
    expect.stringContaining("still writing a draft"),
  );
  await waitFor(() =>
    expect(screen.queryByRole("region", { name: "New agent" })).toBeNull(),
  );
  pending.resolve(agentProposal);
  await new Promise((resolve) => setTimeout(resolve, 0));

  fireEvent.click(screen.getByRole("button", { name: "New agent" }));
  await screen.findByRole("region", { name: "New agent" });
  expect(value("Name")).toBe("");
  expect(screen.queryByText("Why it was written this way")).toBeNull();
});

it("names the primary action and says what is missing", async () => {
  renderView("agents");
  fireEvent.click(await screen.findByRole("button", { name: "New agent" }));
  const create = screen.getByRole("button", {
    name: "Create agent",
  }) as HTMLButtonElement;
  expect(create.disabled).toBe(true);
  const reason = () =>
    document.getElementById(create.getAttribute("aria-describedby") ?? "")
      ?.textContent;
  expect(reason()).toBe(
    "Add a name, a description and instructions to create this agent.",
  );
  fireEvent.change(screen.getByLabelText("Name"), { target: { value: "A" } });
  fireEvent.change(screen.getByLabelText("Description"), {
    target: { value: "B" },
  });
  expect(reason()).toBe("Add instructions to create this agent.");
  fireEvent.change(screen.getByLabelText("Instructions"), {
    target: { value: "C" },
  });
  expect(create.getAttribute("aria-describedby")).toBeNull();
  expect(create.disabled).toBe(false);
  expect(screen.queryByRole("button", { name: /Save master/ })).toBeNull();
});

it("labels the team create button and explains the agent requirement", async () => {
  renderView("groups");
  fireEvent.click(await screen.findByRole("button", { name: "New team" }));
  const create = screen.getByRole("button", { name: "Create team" });
  expect(create.getAttribute("aria-describedby")).toBeTruthy();
  expect(
    screen.getByText(
      "Add a name and pick at least one agent to create this team.",
    ),
  ).toBeTruthy();
});

it("explains and checks the skill name and inserts a starter SKILL.md", async () => {
  vi.spyOn(window, "confirm").mockReturnValue(true);
  renderView("library");
  fireEvent.click(await screen.findByRole("button", { name: "New skill" }));
  const name = screen.getByLabelText("Name");
  const hint = document.getElementById(
    name.getAttribute("aria-describedby") ?? "",
  );
  expect(hint?.textContent).toContain(
    "lowercase letters, numbers and single hyphens",
  );
  const starter = screen.getByRole("button", {
    name: "Insert starter",
  }) as HTMLButtonElement;
  expect(starter.disabled).toBe(true);

  fireEvent.change(name, { target: { value: "Release Notes" } });
  expect(name.getAttribute("aria-invalid")).toBe("true");
  expect(hint?.textContent).toContain("try “release-notes”");
  expect(
    screen.getByText(
      "Add a valid skill name and the SKILL.md contents to create this skill.",
    ),
  ).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Use “release-notes”" }));
  expect(value("Name")).toBe("release-notes");
  expect(name.getAttribute("aria-invalid")).toBe("false");
  expect(hint?.textContent).toContain("This name works.");

  fireEvent.click(starter);
  await waitFor(() =>
    expect(value("SKILL.md")).toContain("---\nname: release-notes\n"),
  );
  expect(value("SKILL.md")).toContain("description:");
  expect(
    (screen.getByRole("button", { name: "Create skill" }) as HTMLButtonElement)
      .disabled,
  ).toBe(false);
  fireEvent.change(name, { target: { value: "other-name" } });
  expect(screen.getByText(/doesn’t match the Name field/)).toBeTruthy();
});
