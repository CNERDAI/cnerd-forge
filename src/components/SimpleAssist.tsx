import { useEffect, useId } from "react";
import type { MasterKind } from "../modules/persistence/forge-simple";
import { DefinitionProposalDiff } from "./DefinitionProposalDiff";
import type { ModelCatalog } from "./simple-assist";

/**
 * AI help for the simple Agents, Skills and Teams editors.
 *
 * Nothing here saves anything: every result only fills the editor, and the
 * user still creates or saves the item explicitly.
 */

export function ModelPicker({
  catalog,
  disabled,
}: {
  catalog: ModelCatalog;
  disabled: boolean;
}) {
  const { ensure } = catalog;
  useEffect(() => {
    ensure();
  }, [ensure]);

  if (catalog.status === "ready") {
    return (
      <label className="simple-field simple-model-field">
        Model to help
        <select
          value={catalog.model}
          disabled={disabled}
          onChange={(event) => catalog.setModel(event.target.value)}
        >
          {catalog.models.map(({ id, displayName, isDefault }) => (
            <option key={id} value={id}>
              {displayName}
              {isDefault ? " (default)" : ""}
            </option>
          ))}
        </select>
      </label>
    );
  }
  return (
    <p className="simple-hint simple-model-note" role="status">
      {catalog.status === "unavailable"
        ? "The model list isn’t available right now, so Forge will use your default model."
        : "Loading models…"}
    </p>
  );
}

const describeCopy: Record<
  MasterKind,
  { heading: string; placeholder: string; running: string }
> = {
  agent: {
    heading: "Describe the agent you want",
    placeholder:
      "For example: Reviews pull requests for security problems, explains each risk in plain words and suggests a fix. It never edits files itself.",
    running: "Writing your agent’s name, description and instructions…",
  },
  skill: {
    heading: "Describe the skill you want",
    placeholder:
      "For example: Write release notes from the pull requests merged since the last tag, grouped into features, fixes and breaking changes.",
    running: "Writing your skill’s name and SKILL.md…",
  },
  team: {
    heading: "Describe the team you want",
    placeholder:
      "For example: A documentation crew that drafts guides, checks every code sample still runs and reviews the tone before anything is published.",
    running: "Choosing agents and skills from your library for this team…",
  },
};

export interface BuildResult {
  rationale: string;
  missingRoles?: string[];
}

export function DescribePanel({
  kind,
  brief,
  onBriefChange,
  catalog,
  running,
  disabled,
  result,
  error,
  onBuild,
  onUndo,
}: {
  kind: MasterKind;
  brief: string;
  onBriefChange: (value: string) => void;
  catalog: ModelCatalog;
  running: boolean;
  disabled: boolean;
  result: BuildResult | null;
  error: string | null;
  onBuild: () => void;
  onUndo: () => void;
}) {
  const id = useId();
  const copy = describeCopy[kind];
  const locked = running || disabled;
  return (
    <section className="simple-assist simple-describe" aria-busy={running}>
      <h3 id={`${id}-title`}>{copy.heading}</h3>
      <p className="simple-hint" id={`${id}-hint`}>
        Say what it should do and how it should behave. Forge fills in the form
        for you to check, change and then create.
      </p>
      <textarea
        aria-labelledby={`${id}-title`}
        aria-describedby={`${id}-hint`}
        rows={3}
        value={brief}
        placeholder={copy.placeholder}
        disabled={locked}
        onChange={(event) => onBriefChange(event.target.value)}
      />
      <div className="simple-assist-controls">
        <ModelPicker catalog={catalog} disabled={locked} />
        <button
          className="button button-primary"
          type="button"
          disabled={locked || !brief.trim()}
          onClick={onBuild}
        >
          {running ? "Building…" : "Build it for me"}
        </button>
      </div>
      <div aria-live="polite" role="status" className="simple-assist-status">
        {running && (
          <p className="simple-hint">
            {copy.running} This can take up to two minutes.
          </p>
        )}
      </div>
      {error && (
        <p className="simple-error" role="alert">
          Couldn’t build it: {error}
        </p>
      )}
      {result && !running && (
        <div className="simple-assist-result">
          <div className="simple-assist-result-head">
            <strong>Why it was written this way</strong>
            <button
              className="button button-secondary"
              type="button"
              disabled={disabled}
              onClick={onUndo}
            >
              Undo
            </button>
          </div>
          <p>{result.rationale}</p>
          {result.missingRoles && result.missingRoles.length > 0 && (
            <div className="simple-callout" role="note">
              <p>
                <strong>No agent in your library covers:</strong>{" "}
                {result.missingRoles.join(", ")}.
              </p>
              <p>
                You can create those agents on the Agents tab and add them to
                this team later.
              </p>
            </div>
          )}
        </div>
      )}
      {!result && (
        <p className="simple-hint simple-assist-skip">
          Or write it yourself below.
        </p>
      )}
    </section>
  );
}

export interface RevisionSuggestion {
  before: string;
  text: string;
  rationale: string;
}

export function HelpMeWritePanel({
  panelId,
  fieldLabel,
  request,
  onRequestChange,
  catalog,
  running,
  disabled,
  blockedReason,
  suggestion,
  error,
  onSuggest,
  onApply,
  onDiscard,
}: {
  panelId: string;
  fieldLabel: string;
  request: string;
  onRequestChange: (value: string) => void;
  catalog: ModelCatalog;
  running: boolean;
  disabled: boolean;
  blockedReason: string | null;
  suggestion: RevisionSuggestion | null;
  error: string | null;
  onSuggest: () => void;
  onApply: () => void;
  onDiscard: () => void;
}) {
  const locked = running || disabled;
  const requestLabel = `What should change in ${fieldLabel}?`;
  return (
    <section
      id={panelId}
      className="simple-assist simple-help"
      aria-label={`Help me write ${fieldLabel}`}
      aria-busy={running}
    >
      <label className="simple-field">
        <span className="simple-assist-label">What should change?</span>
        <textarea
          aria-label={requestLabel}
          rows={2}
          value={request}
          disabled={locked}
          placeholder="For example: Make it stricter about citing sources, or shorten it to the essentials."
          onChange={(event) => onRequestChange(event.target.value)}
        />
      </label>
      <div className="simple-assist-controls">
        <ModelPicker catalog={catalog} disabled={locked} />
        <button
          className="button button-secondary"
          type="button"
          disabled={locked || Boolean(blockedReason) || !request.trim()}
          onClick={onSuggest}
        >
          {running ? "Writing…" : "Suggest a rewrite"}
        </button>
      </div>
      {blockedReason && <p className="simple-hint">{blockedReason}</p>}
      <div aria-live="polite" role="status" className="simple-assist-status">
        {running && (
          <p className="simple-hint">
            Writing a new version of {fieldLabel}. This can take up to two
            minutes.
          </p>
        )}
      </div>
      {error && (
        <p className="simple-error" role="alert">
          Couldn’t write a suggestion: {error}
        </p>
      )}
      {suggestion && !running && (
        <div className="simple-assist-result">
          <strong>Suggested {fieldLabel}</strong>
          <p>{suggestion.rationale}</p>
          <DefinitionProposalDiff
            current={suggestion.before}
            proposed={suggestion.text}
            fileName={fieldLabel}
          />
          <div className="simple-assist-controls">
            <button
              className="button button-primary"
              type="button"
              disabled={disabled}
              onClick={onApply}
            >
              Apply to editor
            </button>
            <button
              className="button button-secondary"
              type="button"
              onClick={onDiscard}
            >
              Discard
            </button>
          </div>
          <p className="simple-hint">
            Applying only changes the editor. Nothing is saved until you choose
            to save.
          </p>
        </div>
      )}
    </section>
  );
}
