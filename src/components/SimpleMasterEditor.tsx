import { confirmAction } from "../modules/core/confirm";
import type { NavigationGuard } from "../modules/core/navigation-guard";
import {
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";
import type {
  AgentGroup,
  AgentGroupDraft,
  AgentProfile,
  RuntimeModel,
} from "../modules/core/types";
import { backend, errorMessage } from "../modules/persistence/backend";
import {
  simpleForge,
  type ForgeRevisionField,
  type MasterKind,
  type MasterLibrary,
} from "../modules/persistence/forge-simple";
import {
  DescribePanel,
  HelpMeWritePanel,
  type BuildResult,
  type RevisionSuggestion,
} from "./SimpleAssist";
import {
  frontmatterName,
  isValidSkillName,
  skillStarter,
  suggestSkillName,
  useModelCatalog,
} from "./simple-assist";

export type MasterItem =
  | { kind: "agent"; value: AgentProfile }
  | { kind: "skill"; value: MasterLibrary["skills"][number] }
  | { kind: "team"; value: AgentGroup };

interface Draft extends AgentGroupDraft {
  instructions: string;
}

interface EditorState {
  draft: Draft;
  version: string;
}

const reviewLabels: Record<string, string> = {
  "no-change": "No change needed",
  "change-proposed": "Changes proposed",
  "manual-review": "Manual review needed",
  "insufficient-evidence": "Insufficient evidence",
};

const kindLabel: Record<MasterKind, string> = {
  agent: "Agent",
  skill: "Skill",
  team: "Team",
};

function readInitial(item: MasterItem | null): EditorState {
  const value = item?.value;
  return {
    version:
      item?.kind === "agent" || item?.kind === "team"
        ? String(item.value.revision)
        : "",
    draft: {
      name: value?.name ?? "",
      description: value?.description ?? "",
      instructions: item?.kind === "agent" ? item.value.instructions : "",
      agents:
        item?.kind === "team"
          ? item.value.agents.map(({ sourceKind, sourceId, isDefault }) => ({
              sourceKind,
              sourceId,
              isDefault,
            }))
          : [],
      skillIds:
        item?.kind === "team"
          ? item.value.skills.map(({ skillId }) => skillId)
          : [],
      category: item?.kind === "team" ? item.value.category : undefined,
      packVersion: item?.kind === "team" ? item.value.packVersion : undefined,
    },
  };
}

type Guard = NavigationGuard;

type AssistTask = "build" | ForgeRevisionField;

interface HelpState {
  open: boolean;
  request: string;
  suggestion: RevisionSuggestion | null;
  error: string | null;
}

const closedHelp: HelpState = {
  open: false,
  request: "",
  suggestion: null,
  error: null,
};

/** "a, b and c" */
function listWords(words: string[]) {
  return words.length <= 1
    ? (words[0] ?? "")
    : `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
}

export function SimpleMasterEditor({
  kind,
  item,
  library,
  guard,
  onSaved,
  onClose,
}: {
  kind: MasterKind;
  item: MasterItem | null;
  library: MasterLibrary;
  guard: RefObject<Guard | null>;
  onSaved: (id: string, message: string) => Promise<void>;
  onClose: () => void;
}) {
  const id = item?.kind === "skill" ? item.value.masterId : item?.value.id;
  const label = kindLabel[kind];
  const heading = useRef<HTMLHeadingElement>(null);
  const historyRef = useRef<HTMLElement>(null);
  const formId = useId();
  const readOnly = item?.kind === "team" && item.value.kind === "builtin";
  const [base, setBase] = useState(() => readInitial(item));
  const [draft, setDraft] = useState(() => readInitial(item).draft);
  const [loadingSkill, setLoadingSkill] = useState(
    kind === "skill" && Boolean(id),
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [revisions, setRevisions] = useState<Awaited<
    ReturnType<typeof simpleForge.revisions>
  > | null>(null);
  const [revisionPreview, setRevisionPreview] = useState<{
    revisionId: string;
    detail: Awaited<ReturnType<typeof simpleForge.readRevision>>;
  } | null>(null);
  const [brief, setBrief] = useState("");
  const [built, setBuilt] = useState<{
    result: BuildResult;
    previous: Draft;
    applied: Draft;
  } | null>(null);
  const [buildError, setBuildError] = useState<string | null>(null);
  const [help, setHelp] = useState<Record<ForgeRevisionField, HelpState>>({
    description: closedHelp,
    instructions: closedHelp,
  });
  const [assistTask, setAssistTask] = useState<AssistTask | null>(null);
  const [focusRequest, setFocusRequest] = useState<{
    target: "name" | ForgeRevisionField;
    count: number;
  } | null>(null);
  const catalog = useModelCatalog();
  const requestSeq = useRef(0);
  const nameRef = useRef<HTMLInputElement>(null);
  const descriptionRef = useRef<HTMLTextAreaElement>(null);
  const instructionsRef = useRef<HTMLTextAreaElement>(null);
  const nameHintId = useId();
  const reasonId = useId();
  const [models, setModels] = useState<RuntimeModel[] | null>(null);
  const [model, setModel] = useState("");
  const [modelReview, setModelReview] = useState<Awaited<
    ReturnType<typeof simpleForge.reviewModel>
  > | null>(null);
  const dirty = JSON.stringify(draft) !== JSON.stringify(base.draft);
  const pendingEdits =
    dirty ||
    assistTask !== null ||
    Boolean(brief.trim() || modelReview?.proposal) ||
    Object.values(help).some(
      ({ request, suggestion }) => request.trim() || suggestion,
    );

  useEffect(() => {
    heading.current?.focus();
  }, []);

  useEffect(() => {
    // A reply that arrives after this editor closed or switched is ignored.
    const seq = requestSeq;
    return () => {
      seq.current += 1;
    };
  }, []);

  useEffect(() => {
    if (!focusRequest) return;
    const target =
      focusRequest.target === "name"
        ? nameRef.current
        : focusRequest.target === "description"
          ? descriptionRef.current
          : instructionsRef.current;
    target?.focus();
  }, [focusRequest]);

  useEffect(() => {
    const checkNavigation = () => {
      if (busy) return false;
      if (!pendingEdits) return true;
      return confirmAction(
        assistTask
          ? "Forge is still writing a draft. Leave and discard it and any unsaved changes?"
          : "Discard unsaved changes?",
      );
    };
    guard.current = checkNavigation;
    return () => {
      if (guard.current === checkNavigation) guard.current = null;
    };
  }, [busy, pendingEdits, assistTask, guard]);

  useEffect(() => {
    if (revisions) historyRef.current?.scrollIntoView?.({ block: "nearest" });
  }, [revisions]);

  useEffect(() => {
    if (kind !== "skill" || !id) return;
    let current = true;
    void simpleForge
      .readSkill(id)
      .then((result) => {
        if (!current) return;
        setBase((state) => ({
          version: result.fingerprint,
          draft: { ...state.draft, instructions: result.contents },
        }));
        setDraft((state) => ({ ...state, instructions: result.contents }));
        setLoadingSkill(false);
      })
      .catch((cause) => {
        if (!current) return;
        setError(errorMessage(cause));
        setLoadingSkill(false);
      });
    return () => {
      current = false;
    };
  }, [id, kind]);

  const unavailable =
    busy || loadingSkill || (kind === "skill" && Boolean(id) && !base.version);
  const disabled = unavailable || assistTask !== null;
  const locked = disabled || readOnly;
  const checksSkillName = kind === "skill" && !id;
  const skillName = draft.name.trim();
  const skillNameValid = isValidSkillName(skillName);
  const missingParts = [
    !draft.name.trim()
      ? "a name"
      : checksSkillName && !skillNameValid && "a valid skill name",
    kind === "agent" && !draft.description.trim() && "a description",
    kind === "agent" && !draft.instructions.trim() && "instructions",
    kind === "skill" && !draft.instructions.trim() && "the SKILL.md contents",
  ].filter((part): part is string => Boolean(part));
  const goal = id ? "to save your changes" : `to create this ${kind}`;
  const missingReason =
    kind === "team" && (missingParts.length || draft.agents.length === 0)
      ? `${missingParts.length ? "Add a name and pick" : "Pick"} at least one agent ${goal}.`
      : missingParts.length
        ? `Add ${listWords(missingParts)} ${goal}.`
        : null;
  const missing = missingReason !== null;

  async function perform(action: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await action();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  function update<Key extends keyof Draft>(field: Key, value: Draft[Key]) {
    setDraft((current) => ({ ...current, [field]: value }));
  }

  function offerContents(incoming: {
    name: string;
    description: string;
    instructions: string;
  }) {
    setDraft((current) => ({
      ...current,
      name: kind === "skill" && id ? current.name : incoming.name,
      description: incoming.description,
      instructions: incoming.instructions,
    }));
    setModelReview(null);
  }

  /** Run one AI request; drop its reply if the editor moved on meanwhile. */
  async function runAssist<T>(
    task: AssistTask,
    call: () => Promise<T>,
    onDone: (result: T) => void,
    onFail: (message: string) => void,
  ) {
    const ticket = ++requestSeq.current;
    setAssistTask(task);
    try {
      const result = await call();
      if (ticket === requestSeq.current) onDone(result);
    } catch (cause) {
      if (ticket === requestSeq.current) onFail(errorMessage(cause));
    } finally {
      if (ticket === requestSeq.current) setAssistTask(null);
    }
  }

  async function build() {
    const request = brief.trim();
    if (!request) return;
    if (
      dirty &&
      !(await confirmAction(
        "Replace what you have written with a new draft? You can undo this afterwards.",
      ))
    )
      return;
    setBuildError(null);
    const previous = draft;
    const fill = (next: Draft, result: BuildResult) => {
      setDraft(next);
      setBuilt({ result, previous, applied: next });
      setFocusRequest((current) => ({
        target: "name",
        count: (current?.count ?? 0) + 1,
      }));
    };
    if (kind === "team") {
      await runAssist(
        "build",
        () => simpleForge.draftTeam(request, catalog.chosen),
        (proposal) => {
          const agents = proposal.agents
            .filter(({ sourceId, sourceKind }) =>
              agentChoices.some(
                (choice) =>
                  choice.sourceId === sourceId &&
                  choice.sourceKind === sourceKind,
              ),
            )
            .map(({ sourceKind, sourceId, isDefault }) => ({
              sourceKind,
              sourceId,
              isDefault: proposal.defaultAgentId
                ? sourceId === proposal.defaultAgentId
                : isDefault,
            }));
          if (agents.length && !agents.some(({ isDefault }) => isDefault))
            agents[0] = { ...agents[0], isDefault: true };
          fill(
            {
              ...previous,
              name: proposal.name,
              description: proposal.description,
              agents,
              skillIds: proposal.skillIds.filter((skillId) =>
                allSkillChoices.some((choice) => choice.skillId === skillId),
              ),
            },
            {
              rationale: proposal.rationale,
              missingRoles: proposal.missingRoles,
            },
          );
        },
        setBuildError,
      );
      return;
    }
    await runAssist(
      "build",
      () => simpleForge.draft(kind, request, catalog.chosen),
      (proposal) =>
        fill(
          {
            ...previous,
            name: proposal.name,
            description: proposal.description,
            instructions: proposal.instructions,
          },
          { rationale: proposal.rationale },
        ),
      setBuildError,
    );
  }

  async function undoBuild() {
    if (!built) return;
    if (
      JSON.stringify(draft) !== JSON.stringify(built.applied) &&
      !(await confirmAction(
        "Undo the draft? This also removes the edits you made after it was built.",
      ))
    )
      return;
    setDraft(built.previous);
    setBuilt(null);
  }

  function updateHelp(field: ForgeRevisionField, change: Partial<HelpState>) {
    setHelp((current) => ({
      ...current,
      [field]: { ...current[field], ...change },
    }));
  }

  async function toggleHelp(field: ForgeRevisionField) {
    const state = help[field];
    if (!state.open) {
      updateHelp(field, { open: true });
      return;
    }
    if (
      (state.request.trim() || state.suggestion) &&
      !(await confirmAction("Close this panel and discard what is in it?"))
    )
      return;
    updateHelp(field, closedHelp);
  }

  function suggest(field: ForgeRevisionField) {
    if (kind === "team") return;
    const request = help[field].request.trim();
    const before = draft[field];
    updateHelp(field, { suggestion: null, error: null });
    void runAssist(
      field,
      () =>
        simpleForge.revise(
          kind,
          field,
          {
            name: draft.name,
            description: draft.description,
            instructions: draft.instructions,
          },
          request,
          catalog.chosen,
        ),
      (result) =>
        updateHelp(field, {
          suggestion: {
            before,
            text: result.text,
            rationale: result.rationale,
          },
        }),
      (message) => updateHelp(field, { error: message }),
    );
  }

  async function applySuggestion(field: ForgeRevisionField) {
    const suggestion = help[field].suggestion;
    if (!suggestion) return;
    if (
      draft[field] !== suggestion.before &&
      !(await confirmAction(
        "This field changed after the suggestion was written. Replace it anyway?",
      ))
    )
      return;
    update(field, suggestion.text);
    updateHelp(field, closedHelp);
    setFocusRequest((current) => ({
      target: field,
      count: (current?.count ?? 0) + 1,
    }));
  }

  function helpPanel(field: ForgeRevisionField, fieldLabel: string) {
    if (kind === "team" || readOnly) return undefined;
    const state = help[field];
    const panelId = `${formId}-help-${field}`;
    return {
      button: (
        <button
          className="simple-text-toggle"
          type="button"
          aria-expanded={state.open}
          aria-controls={state.open ? panelId : undefined}
          aria-label={`Help me write ${fieldLabel}`}
          onClick={() => void toggleHelp(field)}
        >
          {state.open ? "Close help" : "Help me write"}
        </button>
      ),
      panel: state.open ? (
        <HelpMeWritePanel
          panelId={panelId}
          fieldLabel={fieldLabel}
          request={state.request}
          onRequestChange={(request) => updateHelp(field, { request })}
          catalog={catalog}
          running={assistTask === field}
          disabled={locked}
          blockedReason={
            kind === "skill" && !draft.name.trim()
              ? "Add a skill name first so the rewrite keeps the right name."
              : null
          }
          suggestion={state.suggestion}
          error={state.error}
          onSuggest={() => suggest(field)}
          onApply={() => void applySuggestion(field)}
          onDiscard={() => updateHelp(field, { suggestion: null, error: null })}
        />
      ) : null,
    };
  }

  async function insertStarter() {
    if (
      draft.instructions.trim() &&
      !(await confirmAction("Replace the current SKILL.md with a starter?"))
    )
      return;
    update("instructions", skillStarter(skillName));
    setFocusRequest((current) => ({
      target: "instructions",
      count: (current?.count ?? 0) + 1,
    }));
  }

  async function save() {
    const { instructions, ...definition } = draft;
    const expectedRevision = id ? Number(base.version) : undefined;
    let savedId: string;

    if (kind === "agent") {
      const saved = await simpleForge.saveAgent(id, expectedRevision, {
        name: definition.name,
        description: definition.description,
        instructions,
      });
      savedId = saved.id;
      const next = readInitial({ kind: "agent", value: saved });
      setBase(next);
      setDraft(next.draft);
    } else if (kind === "team") {
      const saved = await simpleForge.saveTeam(
        id,
        expectedRevision,
        definition,
      );
      savedId = saved.id;
      const next = readInitial({ kind: "team", value: saved });
      setBase(next);
      setDraft(next.draft);
    } else {
      savedId = await simpleForge.saveSkill(
        id,
        base.version || undefined,
        definition.name,
        instructions,
      );
      setBase({ draft, version: "" });
    }
    setRevisions(null);
    setRevisionPreview(null);
    setModelReview(null);
    await onSaved(savedId, id ? "Changes saved." : `${label} created.`);
  }

  const agentChoices = library.agents
    .filter(({ state }) => state === "active")
    .map(({ id: sourceId, name }) => ({
      sourceId,
      sourceKind: "library",
      name,
    }));
  if (item?.kind === "team") {
    for (const member of item.value.agents) {
      if (
        !agentChoices.some(
          ({ sourceId, sourceKind }) =>
            sourceId === member.sourceId && sourceKind === member.sourceKind,
        )
      ) {
        agentChoices.push({
          sourceId: member.sourceId,
          sourceKind: member.sourceKind,
          name: member.name,
        });
      }
    }
  }

  const skillChoices = library.teamSkillCatalog.filter(
    ({ state }) => state === "active",
  );
  const unavailableSkills =
    item?.kind === "team"
      ? item.value.skills.filter(
          ({ skillId }) =>
            !skillChoices.some(({ id: idValue }) => idValue === skillId),
        )
      : [];
  const allSkillChoices = [
    ...skillChoices.map(({ id: skillId, displayName, name }) => ({
      skillId,
      name: displayName || name,
    })),
    ...unavailableSkills.map(({ skillId, name }) => ({ skillId, name })),
  ];

  return (
    <section
      className="simple-section simple-editor"
      aria-labelledby="simple-editor-title"
      aria-busy={disabled}
    >
      <header className="simple-editor-header">
        {item && (
          <span className="simple-eyebrow">
            {readOnly ? "Built-in team" : label}
          </span>
        )}
        <h2 ref={heading} id="simple-editor-title" tabIndex={-1}>
          {item ? item.value.name : `New ${kind}`}
        </h2>
        {readOnly && (
          <p>This team is built in. Duplicate it to make an editable copy.</p>
        )}
        {loadingSkill && <p role="status">Loading skill contents…</p>}
        {error && (
          <p className="simple-error" role="alert">
            {error}
          </p>
        )}
      </header>
      <div className="simple-scroll simple-editor-body">
        {!id && !readOnly && (
          <DescribePanel
            kind={kind}
            brief={brief}
            onBriefChange={setBrief}
            catalog={catalog}
            running={assistTask === "build"}
            disabled={
              unavailable || (assistTask !== null && assistTask !== "build")
            }
            result={built?.result ?? null}
            error={buildError}
            onBuild={() => void build()}
            onUndo={() => void undoBuild()}
          />
        )}
        <form
          id={formId}
          className="simple-editor-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!disabled && !readOnly && !missing && dirty) void perform(save);
          }}
        >
          <fieldset className="simple-definition-fields" disabled={locked}>
            <label className="simple-field">
              Name
              <input
                ref={nameRef}
                required
                value={draft.name}
                readOnly={kind === "skill" && Boolean(id)}
                aria-invalid={
                  checksSkillName && skillName !== "" && !skillNameValid
                }
                aria-describedby={checksSkillName ? nameHintId : undefined}
                onChange={(event) => update("name", event.target.value)}
              />
            </label>
            {checksSkillName && (
              <SkillNameHint
                id={nameHintId}
                name={skillName}
                valid={skillNameValid}
                onUseSuggestion={(name) => update("name", name)}
              />
            )}
            {kind !== "skill" && (
              <TextAreaField
                label="Description"
                rows={2}
                growLimit={200}
                required={kind === "agent"}
                value={draft.description}
                fieldRef={descriptionRef}
                assist={
                  kind === "agent"
                    ? helpPanel("description", "Description")
                    : undefined
                }
                onChange={(value) => update("description", value)}
              />
            )}
          </fieldset>
          {item?.kind === "agent" && (
            <details className="simple-section simple-panel">
              <summary>Details</summary>
              <dl className="simple-details">
                <div>
                  <dt>Runtime</dt>
                  <dd>
                    {item.value.defaultExecutionTarget?.providerId ?? "codex"}
                  </dd>
                </div>
                <div>
                  <dt>Model preference</dt>
                  <dd>
                    {item.value.defaultExecutionTarget?.modelPolicy === "pinned"
                      ? (item.value.defaultExecutionTarget.modelId ??
                        "Pinned model unavailable")
                      : "Automatic"}
                  </dd>
                </div>
                <div>
                  <dt>Reasoning effort</dt>
                  <dd>
                    {item.value.defaultExecutionTarget?.reasoningEffort ??
                      "Automatic"}
                  </dd>
                </div>
                <div>
                  <dt>Definition permissions</dt>
                  <dd>
                    {item.value.sandboxMode === "workspace-write"
                      ? "Read and write within workspace"
                      : "Read-only"}
                  </dd>
                </div>
              </dl>
              <p>Open Advanced to edit runtime preferences and permissions.</p>
            </details>
          )}
          {id && kind !== "team" && (
            <details className="simple-section simple-panel">
              <summary>Model review</summary>
              {models === null ? (
                <button
                  className="button button-secondary"
                  type="button"
                  disabled={disabled}
                  onClick={() =>
                    void perform(async () => {
                      const catalog = await simpleForge.listModels();
                      setModels(catalog);
                      setModel(
                        catalog.find(({ isDefault }) => isDefault)?.id ??
                          catalog[0]?.id ??
                          "",
                      );
                    })
                  }
                >
                  Load available models
                </button>
              ) : models.length === 0 ? (
                <p>No models available.</p>
              ) : (
                <div className="simple-actions">
                  <label className="simple-field">
                    Model
                    <select
                      value={model}
                      disabled={disabled}
                      onChange={(event) => {
                        setModel(event.target.value);
                        setModelReview(null);
                      }}
                    >
                      {models.map(({ id: modelId, displayName }) => (
                        <option key={modelId} value={modelId}>
                          {displayName}
                        </option>
                      ))}
                    </select>
                  </label>
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={disabled || dirty || !model}
                    onClick={() =>
                      void perform(async () => {
                        setModelReview(null);
                        setModelReview(
                          await simpleForge.reviewModel(model, kind, id),
                        );
                      })
                    }
                  >
                    Review saved version
                  </button>
                </div>
              )}
              {dirty && (
                <p>Save your edits to request a review of that version.</p>
              )}
              {modelReview && (
                <div className="simple-proposal">
                  <p>
                    <strong>
                      {reviewLabels[modelReview.status] ?? modelReview.status}
                    </strong>
                  </p>
                  <p>{modelReview.rationale}</p>
                  <p>
                    Checked{" "}
                    <time dateTime={modelReview.checked_at}>
                      {new Date(modelReview.checked_at).toLocaleString()}
                    </time>
                  </p>
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={disabled}
                    onClick={() =>
                      void perform(() =>
                        backend.openExternalUrl(modelReview.source),
                      )
                    }
                  >
                    Open official guidance
                  </button>
                  {modelReview.proposal && (
                    <>
                      <h3>{modelReview.proposal.name}</h3>
                      <p>{modelReview.proposal.description}</p>
                      <div className="simple-comparison">
                        <div>
                          <h4>Current instructions</h4>
                          <pre>{base.draft.instructions}</pre>
                        </div>
                        <div>
                          <h4>Proposed instructions</h4>
                          <pre>{modelReview.proposal.instructions}</pre>
                        </div>
                      </div>
                      {modelReview.base_version !== base.version && (
                        <p>
                          The saved {kind} changed. Review the current version
                          again.
                        </p>
                      )}
                      <button
                        className="button button-secondary"
                        type="button"
                        disabled={
                          disabled ||
                          dirty ||
                          modelReview.base_version !== base.version
                        }
                        onClick={() => {
                          if (modelReview.proposal)
                            offerContents(modelReview.proposal);
                        }}
                      >
                        Use proposed edits
                      </button>
                    </>
                  )}
                </div>
              )}
            </details>
          )}
          {kind !== "team" && (
            <fieldset className="simple-definition-fields" disabled={locked}>
              <TextAreaField
                label={kind === "skill" ? "SKILL.md" : "Instructions"}
                hint={
                  checksSkillName
                    ? skillFileHint(skillName, draft.instructions)
                    : undefined
                }
                rows={10}
                expandable
                required
                spellCheck={kind !== "skill"}
                monospace={kind === "skill"}
                value={draft.instructions}
                fieldRef={instructionsRef}
                assist={helpPanel(
                  "instructions",
                  kind === "skill" ? "SKILL.md" : "Instructions",
                )}
                extraAction={
                  checksSkillName ? (
                    <button
                      className="simple-text-toggle"
                      type="button"
                      disabled={!skillNameValid}
                      title={
                        skillNameValid
                          ? undefined
                          : "Add a valid skill name first"
                      }
                      onClick={() => void insertStarter()}
                    >
                      Insert starter
                    </button>
                  ) : undefined
                }
                onChange={(value) => update("instructions", value)}
              />
            </fieldset>
          )}
          {kind === "team" && (
            <>
              <ChoiceGroup
                legend="Team agents"
                noun="agents"
                locked={locked}
                initialSelectedOnly={readOnly}
                emptyText="Create an agent on the Agents tab first, or duplicate a built-in team."
                choices={agentChoices.map(({ sourceId, sourceKind, name }) => {
                  const member = draft.agents.find(
                    (agent) =>
                      agent.sourceId === sourceId &&
                      agent.sourceKind === sourceKind,
                  );
                  return {
                    key: `${sourceKind}:${sourceId}`,
                    name,
                    checked: Boolean(member),
                    onChange: (checked: boolean) => {
                      const agents = checked
                        ? [
                            ...draft.agents,
                            {
                              sourceId,
                              sourceKind,
                              isDefault: draft.agents.length === 0,
                            },
                          ]
                        : draft.agents.filter((agent) => agent !== member);
                      if (
                        agents.length &&
                        !agents.some((agent) => agent.isDefault)
                      ) {
                        agents[0] = { ...agents[0], isDefault: true };
                      }
                      update("agents", agents);
                    },
                  };
                })}
              >
                {draft.agents.length > 0 ? (
                  <label className="simple-field simple-default-agent">
                    Default agent
                    <select
                      value={
                        draft.agents.find((agent) => agent.isDefault)
                          ?.sourceId ?? ""
                      }
                      disabled={locked}
                      onChange={(event) => {
                        update(
                          "agents",
                          draft.agents.map((agent) => ({
                            ...agent,
                            isDefault: agent.sourceId === event.target.value,
                          })),
                        );
                      }}
                    >
                      {draft.agents.map(({ sourceId, sourceKind }) => (
                        <option
                          key={`${sourceKind}:${sourceId}`}
                          value={sourceId}
                        >
                          {agentChoices.find(
                            (agent) =>
                              agent.sourceId === sourceId &&
                              agent.sourceKind === sourceKind,
                          )?.name ?? sourceId}
                        </option>
                      ))}
                    </select>
                  </label>
                ) : (
                  <p className="simple-hint">
                    Pick the agents below. The first one you pick leads the team
                    by default.
                  </p>
                )}
              </ChoiceGroup>
              <ChoiceGroup
                legend="Team skills"
                noun="skills"
                locked={locked}
                initialSelectedOnly={readOnly}
                emptyText="No skills available."
                choices={allSkillChoices.map(({ skillId, name }) => ({
                  key: skillId,
                  name,
                  checked: draft.skillIds.includes(skillId),
                  onChange: (checked: boolean) =>
                    update(
                      "skillIds",
                      checked
                        ? [...draft.skillIds, skillId]
                        : draft.skillIds.filter(
                            (current) => current !== skillId,
                          ),
                    ),
                }))}
              />
            </>
          )}
        </form>
        {revisions && (
          <section
            className="simple-section simple-panel"
            ref={historyRef}
            aria-labelledby="simple-history-title"
          >
            <h3 id="simple-history-title">Version history</h3>
            {revisions.length === 0 ? (
              <p>No saved versions yet.</p>
            ) : (
              <ul className="simple-results">
                {revisions.map((revision) => (
                  <li key={revision.id} className="simple-revision">
                    <span>
                      {revision.action} ·{" "}
                      <time dateTime={revision.createdAt}>
                        {new Date(revision.createdAt).toLocaleString()}
                      </time>
                    </span>
                    <button
                      className="button button-secondary"
                      type="button"
                      disabled={
                        disabled || revisionPreview?.revisionId === revision.id
                      }
                      aria-label={`Review ${revision.action} version from ${new Date(revision.createdAt).toLocaleString()}`}
                      onClick={() => {
                        if (!id) return;
                        void perform(async () => {
                          setRevisionPreview(null);
                          setRevisionPreview({
                            revisionId: revision.id,
                            detail: await simpleForge.readRevision(
                              kind,
                              id,
                              revision.id,
                            ),
                          });
                        });
                      }}
                    >
                      Review version
                    </button>
                  </li>
                ))}
              </ul>
            )}
            {revisionPreview && (
              <section
                className="simple-section"
                aria-label="Version comparison"
              >
                <h4>Version comparison</h4>
                <div className="simple-comparison">
                  <div>
                    <h4>Current saved version</h4>
                    <p>
                      <strong>{base.draft.name}</strong>
                    </p>
                    {base.draft.description && <p>{base.draft.description}</p>}
                    {item?.kind === "team" ? (
                      <pre>
                        {[
                          ...item.value.agents.map(
                            ({ name, isDefault }) =>
                              `Agent: ${name}${isDefault ? " (default)" : ""}`,
                          ),
                          ...item.value.skills.map(
                            ({ name }) => `Skill: ${name}`,
                          ),
                        ].join("\n")}
                      </pre>
                    ) : (
                      <pre>{base.draft.instructions}</pre>
                    )}
                    {item?.kind === "skill" &&
                      item.value.bundleFiles.length > 1 && (
                        <ul>
                          {item.value.bundleFiles.map(({ path }) => (
                            <li key={path}>{path}</li>
                          ))}
                        </ul>
                      )}
                  </div>
                  <div>
                    <h4>Historical version</h4>
                    <p>
                      <strong>{revisionPreview.detail.title}</strong>
                    </p>
                    {revisionPreview.detail.summary && (
                      <p>{revisionPreview.detail.summary}</p>
                    )}
                    {revisionPreview.detail.contents && (
                      <pre>{revisionPreview.detail.contents}</pre>
                    )}
                    {revisionPreview.detail.files.length > 0 && (
                      <ul>
                        {revisionPreview.detail.files.map((path) => (
                          <li key={path}>{path}</li>
                        ))}
                      </ul>
                    )}
                  </div>
                </div>
                <button
                  className="button button-primary"
                  type="button"
                  disabled={disabled || pendingEdits}
                  onClick={async () => {
                    if (
                      !id ||
                      !(await confirmAction(
                        "Restore this version? Forge will keep your current version in history.",
                      ))
                    )
                      return;
                    void perform(async () => {
                      await simpleForge.restore(
                        kind,
                        id,
                        revisionPreview.revisionId,
                        base.version,
                      );
                      setRevisions(null);
                      setRevisionPreview(null);
                      await onSaved(id, "Version restored.");
                    });
                  }}
                >
                  Restore reviewed version
                </button>
              </section>
            )}
            {pendingEdits && (
              <p>
                Save or discard your pending edits before restoring a version.
              </p>
            )}
          </section>
        )}
      </div>
      <div className="simple-actions simple-editor-footer">
        {!readOnly && (
          <>
            <button
              className="button button-primary"
              type="submit"
              form={formId}
              disabled={disabled || missing || !dirty}
              aria-describedby={missingReason ? reasonId : undefined}
            >
              {id ? "Save changes" : `Create ${kind}`}
            </button>
            {missingReason && (
              <span id={reasonId} className="simple-footer-reason">
                {missingReason}
              </span>
            )}
          </>
        )}
        {id && (
          <button
            className="button button-secondary"
            type="button"
            disabled={disabled}
            onClick={async () => {
              if (
                pendingEdits &&
                !(await confirmAction(
                  `Discard unsaved changes and duplicate the saved ${kind}?`,
                ))
              )
                return;
              void perform(async () =>
                onSaved(
                  await simpleForge.duplicate(kind, id),
                  `${label} duplicated.`,
                ),
              );
            }}
          >
            Duplicate
          </button>
        )}
        {id && !readOnly && (
          <button
            className="button button-secondary"
            type="button"
            disabled={disabled}
            aria-expanded={Boolean(revisions)}
            onClick={() => {
              setRevisionPreview(null);
              if (revisions) setRevisions(null);
              else
                void perform(async () =>
                  setRevisions(await simpleForge.revisions(kind, id)),
                );
            }}
          >
            Version history
          </button>
        )}
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={onClose}
        >
          Close editor
        </button>
      </div>
    </section>
  );
}

function SkillNameHint({
  id,
  name,
  valid,
  onUseSuggestion,
}: {
  id: string;
  name: string;
  valid: boolean;
  onUseSuggestion: (name: string) => void;
}) {
  const suggestion = suggestSkillName(name);
  return (
    <div className="simple-name-hint">
      <span id={id} className="simple-hint" aria-live="polite">
        Use lowercase letters, numbers and single hyphens, like “release-notes”.
        This becomes the skill’s folder name.{" "}
        {name !== "" &&
          (valid ? (
            <span className="simple-valid">This name works.</span>
          ) : (
            <span className="simple-invalid">
              “{name}” won’t work yet
              {suggestion && suggestion !== name
                ? `; try “${suggestion}”.`
                : "."}
            </span>
          ))}
      </span>
      {name !== "" && !valid && suggestion && suggestion !== name && (
        <button
          className="simple-text-toggle"
          type="button"
          onClick={() => onUseSuggestion(suggestion)}
        >
          Use “{suggestion}”
        </button>
      )}
    </div>
  );
}

function skillFileHint(name: string, contents: string) {
  const declared = frontmatterName(contents);
  if (declared !== null && name && declared !== name)
    return `The name in SKILL.md (“${declared}”) doesn’t match the Name field (“${name}”). Make them the same.`;
  return "Start with frontmatter holding the skill’s name and a one-line description. “Insert starter” writes one for you.";
}

function TextAreaField({
  label,
  hint,
  value,
  onChange,
  rows,
  required,
  spellCheck,
  monospace,
  expandable,
  growLimit,
  fieldRef,
  assist,
  extraAction,
}: {
  label: string;
  hint?: string;
  value: string;
  onChange: (value: string) => void;
  rows: number;
  required?: boolean;
  spellCheck?: boolean;
  monospace?: boolean;
  expandable?: boolean;
  growLimit?: number;
  fieldRef?: RefObject<HTMLTextAreaElement | null>;
  assist?: { button: ReactNode; panel: ReactNode };
  extraAction?: ReactNode;
}) {
  const id = useId();
  const hintId = `${id}-hint`;
  const ownRef = useRef<HTMLTextAreaElement>(null);
  const field = fieldRef ?? ownRef;
  const [expanded, setExpanded] = useState(false);
  const wasExpanded = useRef(false);

  useLayoutEffect(() => {
    const element = field.current;
    if (!element) return;
    if (expanded) {
      // Fill the editor pane's visible height so long text can be read whole.
      const pane = element.closest(".simple-editor-body");
      const available = pane ? pane.clientHeight - 64 : 0;
      element.style.height = `${Math.max(available, 320)}px`;
      wasExpanded.current = true;
      return;
    }
    if (wasExpanded.current) {
      element.style.height = "";
      wasExpanded.current = false;
    }
    // Grow with the content up to a limit; never shrink below a manual resize.
    const limit = growLimit ?? Math.max(240, window.innerHeight * 0.5);
    if (element.scrollHeight > element.clientHeight) {
      element.style.height = `${Math.min(element.scrollHeight + 2, limit)}px`;
    }
  }, [field, value, expanded, growLimit]);

  return (
    <div
      className={`simple-field simple-textarea${expanded ? " is-expanded" : ""}`}
    >
      <div className="simple-field-label">
        <label htmlFor={id}>{label}</label>
        <span className="simple-field-actions">
          {extraAction}
          {assist?.button}
          {expandable && (
            <button
              className="simple-text-toggle"
              type="button"
              aria-controls={id}
              aria-expanded={expanded}
              aria-label={`${expanded ? "Collapse" : "Expand"} ${label}`}
              onClick={() => {
                setExpanded((current) => !current);
                if (!expanded)
                  field.current?.scrollIntoView?.({ block: "start" });
              }}
            >
              {expanded ? "Collapse" : "Expand"}
            </button>
          )}
        </span>
      </div>
      {assist?.panel}
      {hint && (
        <span id={hintId} className="simple-hint">
          {hint}
        </span>
      )}
      <textarea
        ref={field}
        id={id}
        rows={rows}
        required={required}
        spellCheck={spellCheck}
        aria-describedby={hint ? hintId : undefined}
        className={monospace ? "is-monospace" : undefined}
        value={value}
        onChange={(event) => onChange(event.target.value)}
      />
    </div>
  );
}

interface Choice {
  key: string;
  name: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

function ChoiceGroup({
  legend,
  noun,
  choices,
  locked,
  emptyText,
  initialSelectedOnly,
  children,
}: {
  legend: string;
  noun: string;
  choices: Choice[];
  locked: boolean;
  emptyText: string;
  initialSelectedOnly: boolean;
  children?: ReactNode;
}) {
  const [filter, setFilter] = useState("");
  const [selectedOnly, setSelectedOnly] = useState(initialSelectedOnly);
  const query = filter.trim().toLowerCase();
  const selectedCount = choices.filter(({ checked }) => checked).length;
  const visible = choices.filter(
    ({ name, checked }) =>
      (!selectedOnly || checked) && name.toLowerCase().includes(query),
  );

  return (
    <fieldset className="simple-choices">
      <legend>{legend}</legend>
      {children}
      {choices.length === 0 ? (
        <p className="simple-hint">{emptyText}</p>
      ) : (
        <>
          <div className="simple-choice-toolbar">
            <label className="simple-search">
              <span className="sr-only">Filter {legend.toLowerCase()}</span>
              <input
                type="search"
                placeholder={`Filter ${noun}…`}
                value={filter}
                onChange={(event) => setFilter(event.target.value)}
                onKeyDown={(event) => {
                  // Enter filters; it must not submit the editor form.
                  if (event.key === "Enter") event.preventDefault();
                }}
              />
            </label>
            <span className="simple-count" aria-live="polite">
              {selectedCount} of {choices.length} selected
            </span>
            <label className="simple-toggle">
              <input
                type="checkbox"
                checked={selectedOnly}
                onChange={(event) => setSelectedOnly(event.target.checked)}
              />
              Show selected only
            </label>
          </div>
          <div className="simple-scroll simple-tile-scroll">
            {visible.length === 0 ? (
              <p className="simple-hint">
                {selectedOnly && selectedCount === 0
                  ? `No ${noun} selected yet.`
                  : `No ${noun} match this filter.`}
              </p>
            ) : (
              <ul className="simple-tiles">
                {visible.map(({ key, name, checked, onChange }) => (
                  <li key={key}>
                    <label
                      className={`simple-tile${checked ? " is-selected" : ""}`}
                    >
                      <input
                        type="checkbox"
                        checked={checked}
                        disabled={locked}
                        onChange={(event) => onChange(event.target.checked)}
                      />
                      <span>{name}</span>
                    </label>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </>
      )}
    </fieldset>
  );
}
