import { useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  ChevronDown,
  Copy,
  LoaderCircle,
  RefreshCw,
} from "lucide-react";
import type {
  ProjectAssetRecommendation,
  ProjectRecommendationPreferences,
  ProjectRecommendationReport,
} from "../modules/core/types";

interface ProjectRecommendationPanelProps {
  kind: "skill" | "agent";
  projectId: string;
  projectName: string;
  report: ProjectRecommendationReport | null;
  busy: boolean;
  error: string | null;
  onRefresh: () => Promise<unknown>;
  onAdd: (recommendation: ProjectAssetRecommendation) => Promise<unknown>;
  onSavePreferences: (
    preferences: ProjectRecommendationPreferences,
  ) => Promise<unknown>;
  onClearPreferences: () => Promise<unknown>;
  onManageSources?: () => void;
}

export function ProjectRecommendationPanel({
  kind,
  projectId,
  projectName,
  report,
  busy,
  error,
  onRefresh,
  onAdd,
  onSavePreferences,
  onClearPreferences,
  onManageSources,
}: ProjectRecommendationPanelProps) {
  const recommendations = useMemo(
    () => (kind === "skill" ? report?.skills : report?.agents) ?? [],
    [kind, report],
  );
  const practices = useMemo(
    () => (kind === "skill" ? (report?.generalPractices ?? []) : []),
    [kind, report],
  );
  const availableItems = useMemo(
    () => [...recommendations, ...practices],
    [practices, recommendations],
  );
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [actionBusy, setActionBusy] = useState(false);
  const [rowState, setRowState] = useState<
    Record<string, "adding" | "added" | "failed">
  >({});
  const [notice, setNotice] = useState<string | null>(null);
  const automaticRequest = useRef<string | null>(null);

  useEffect(() => {
    if (!report && !busy && !error && automaticRequest.current !== projectId) {
      automaticRequest.current = projectId;
      void onRefresh().catch(() => undefined);
    }
  }, [busy, error, onRefresh, projectId, report]);

  useEffect(() => {
    setSelectedIds(new Set());
    setRowState({});
    setNotice(null);
    automaticRequest.current = null;
  }, [projectId]);

  useEffect(() => {
    const available = new Set(availableItems.map((item) => item.id));
    setSelectedIds(
      (current) => new Set([...current].filter((id) => available.has(id))),
    );
  }, [availableItems]);

  function toggleSelection(id: string) {
    setSelectedIds((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function requestRefresh() {
    void onRefresh().catch(() => undefined);
  }

  async function addRecommendations(items: ProjectAssetRecommendation[]) {
    if (items.length === 0 || actionBusy) return;
    setActionBusy(true);
    setNotice(null);
    const failures: string[] = [];
    const failedIds = new Set<string>();
    let added = 0;
    for (const item of items) {
      setRowState((current) => ({ ...current, [item.id]: "adding" }));
      try {
        await onAdd(item);
        added += 1;
        setRowState((current) => ({ ...current, [item.id]: "added" }));
      } catch (addError) {
        failedIds.add(item.id);
        failures.push(
          `${item.name}: ${addError instanceof Error ? addError.message : String(addError)}`,
        );
        setRowState((current) => ({ ...current, [item.id]: "failed" }));
      }
    }
    let refreshFailure: string | null = null;
    try {
      await onRefresh();
    } catch (refreshError) {
      refreshFailure =
        refreshError instanceof Error
          ? refreshError.message
          : String(refreshError);
    }
    setSelectedIds(new Set(failedIds));
    const mutationSummary =
      failures.length > 0
        ? `${added} added. ${failures.length} failed: ${failures.join(" ")}`
        : `${added} ${kind}${added === 1 ? "" : "s"} added to ${projectName}.`;
    setNotice(
      refreshFailure
        ? `${mutationSummary} Inventory refresh failed: ${refreshFailure}. Retry the rescan; successful items will not be copied again.`
        : mutationSummary,
    );
    setActionBusy(false);
  }

  const selected = availableItems.filter((item) => selectedIds.has(item.id));
  const label = kind === "skill" ? "skills" : "agents";
  const stale = Boolean(error && report);
  const allRecommendedSelected =
    recommendations.length > 0 &&
    recommendations.every((item) => selectedIds.has(item.id));

  function toggleAllRecommended() {
    setSelectedIds((current) => {
      const next = new Set(current);
      for (const item of recommendations) {
        if (allRecommendedSelected) next.delete(item.id);
        else next.add(item.id);
      }
      return next;
    });
  }

  return (
    <section
      className="project-recommendations"
      aria-label={`Recommended ${label}`}
    >
      <header className="project-recommendations-header">
        <div>
          <span className="project-setup-kind">Project-aware suggestions</span>
          <h3>
            Recommended {label} for {projectName}
          </h3>
          <p>
            CNERD recommends only {label} with a capability that matches this
            project's purpose. Nothing is copied until you choose it.
          </p>
        </div>
        <div className="project-recommendations-actions">
          <button
            className="button button-secondary"
            type="button"
            onClick={requestRefresh}
            disabled={busy || actionBusy}
          >
            <RefreshCw className={busy ? "is-spinning" : undefined} size={14} />
            Rescan recommendations
          </button>
          <button
            className="button button-primary"
            type="button"
            onClick={() => void addRecommendations(selected)}
            disabled={selected.length === 0 || busy || actionBusy}
          >
            {actionBusy ? (
              <LoaderCircle className="is-spinning" size={14} />
            ) : (
              <Copy size={14} />
            )}
            Add selected{selected.length > 0 ? ` (${selected.length})` : ""}
          </button>
          <button
            className="button button-secondary"
            type="button"
            onClick={toggleAllRecommended}
            disabled={
              recommendations.length === 0 || busy || actionBusy || stale
            }
          >
            {allRecommendedSelected
              ? "Clear recommended"
              : "Select recommended"}
          </button>
        </div>
      </header>

      {notice && (
        <p className="skills-catalog-notice" role="status">
          {notice}
        </p>
      )}
      {error && (
        <div className="project-recommendations-error" role="alert">
          <AlertTriangle size={16} />
          <span>
            {stale
              ? "Previous results are stale because the rescan failed. "
              : ""}
            {error}
          </span>
          <button
            className="button button-secondary"
            type="button"
            onClick={requestRefresh}
            disabled={busy}
          >
            Retry
          </button>
        </div>
      )}
      {report && (
        <RecommendationPurpose
          report={report}
          busy={busy || actionBusy}
          onSave={async (preferences) => {
            await onSavePreferences(preferences);
            setNotice("Project purpose saved. Recommendations were refreshed.");
          }}
          onClear={async () => {
            await onClearPreferences();
            setNotice(
              "Saved purpose cleared. Recommendations now use the applied team or project files.",
            );
          }}
        />
      )}
      {report && (
        <RecommendationDiagnostics
          kind={kind}
          report={report}
          onManageSources={onManageSources}
        />
      )}

      {busy && !report ? (
        <div className="project-recommendations-empty">
          <LoaderCircle className="is-spinning" size={20} />
          <p>Scanning the selected project and matching your {label}…</p>
        </div>
      ) : !error && report?.status === "insufficient-context" ? (
        <div className="project-recommendations-empty">
          <AlertTriangle size={20} />
          <p>
            CNERD needs a project purpose or an applicable Agent Team before it
            can recommend {label}. Add that context above, then rescan.
          </p>
        </div>
      ) : !error && recommendations.length === 0 ? (
        <div className="project-recommendations-empty">
          <Check size={20} />
          <p>
            No applicable {label} were found. Relevant items may already be in
            the project, or the current library may not contain a matching
            capability.
          </p>
        </div>
      ) : (
        <div className="project-recommendations-list">
          {recommendations.map((item) => {
            const state = rowState[item.id];
            return (
              <label
                className={`project-recommendation-row${selectedIds.has(item.id) ? " is-selected" : ""}`}
                key={item.id}
              >
                <input
                  type="checkbox"
                  checked={selectedIds.has(item.id)}
                  onChange={() => toggleSelection(item.id)}
                  disabled={busy || actionBusy || stale || state === "added"}
                  aria-label={`Select ${item.name}`}
                />
                <span className="project-recommendation-copy">
                  <span className="project-recommendation-title">
                    <strong>{item.name}</strong>
                    <small>
                      {item.sourceKind === "bundled"
                        ? "CNERD Core"
                        : "Your library"}
                    </small>
                  </span>
                  {item.description && <span>{item.description}</span>}
                  <em>{item.reason}</em>
                  {item.evidence.length > 0 && (
                    <span className="project-recommendation-evidence">
                      Evidence: {item.evidence.join(" · ")}
                    </span>
                  )}
                </span>
                {state && (
                  <span className={`project-recommendation-state is-${state}`}>
                    {state === "adding"
                      ? "Adding…"
                      : state === "added"
                        ? "Added"
                        : "Failed"}
                  </span>
                )}
              </label>
            );
          })}
        </div>
      )}
      {practices.length > 0 && (
        <section
          className="project-recommendation-practices"
          aria-label="General practices"
        >
          <div>
            <h4>Optional general practices</h4>
            <p>
              Useful working safeguards shown separately from project-specific
              matches.
            </p>
          </div>
          <div className="project-recommendations-list">
            {practices.map((item) => (
              <label
                className={`project-recommendation-row${selectedIds.has(item.id) ? " is-selected" : ""}`}
                key={item.id}
              >
                <input
                  type="checkbox"
                  checked={selectedIds.has(item.id)}
                  onChange={() => toggleSelection(item.id)}
                  disabled={busy || actionBusy || stale}
                  aria-label={`Select ${item.name}`}
                />
                <span className="project-recommendation-copy">
                  <span className="project-recommendation-title">
                    <strong>{item.name}</strong>
                    <small>General practice</small>
                  </span>
                  <span>{item.description}</span>
                  <em>{item.reason}</em>
                </span>
              </label>
            ))}
          </div>
        </section>
      )}
      {report && (
        <footer className="project-recommendations-footer">
          Scanned {new Date(report.scannedAt).toLocaleString()} · Project
          fingerprint {report.projectFingerprint.slice(0, 10)}
        </footer>
      )}
    </section>
  );
}

function RecommendationPurpose({
  report,
  busy,
  onSave,
  onClear,
}: {
  report: ProjectRecommendationReport;
  busy: boolean;
  onSave: (preferences: ProjectRecommendationPreferences) => Promise<void>;
  onClear: () => Promise<void>;
}) {
  const context = useMemo(
    () =>
      report.context ?? {
        purpose: "",
        activity: "",
        domain: "",
        capabilities: [],
        requestedOutputs: [],
        excludedCapabilities: [],
        provenance: "unknown",
        status: "insufficient-context",
        evidence: [],
      },
    [report.context],
  );
  const [purpose, setPurpose] = useState(context.purpose);
  const [activity, setActivity] = useState(context.activity);
  const [domain, setDomain] = useState(context.domain);
  const [capabilities, setCapabilities] = useState(
    context.capabilities.join(", "),
  );
  const [outputs, setOutputs] = useState(context.requestedOutputs.join(", "));
  const [excluded, setExcluded] = useState(
    context.excludedCapabilities.join(", "),
  );
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);

  useEffect(() => {
    setPurpose(context.purpose);
    setActivity(context.activity);
    setDomain(context.domain);
    setCapabilities(context.capabilities.join(", "));
    setOutputs(context.requestedOutputs.join(", "));
    setExcluded(context.excludedCapabilities.join(", "));
  }, [context]);

  const split = (value: string) => [
    ...new Set(
      value
        .split(",")
        .map((item) => item.trim())
        .filter(Boolean),
    ),
  ];
  const source =
    context.provenance === "user-confirmed"
      ? "Saved for this project"
      : context.provenance === "applied-team"
        ? "Inferred from the applied Agent Team"
        : context.provenance === "workspace"
          ? "Inferred from recognized project files"
          : "Purpose needed";

  return (
    <details className="project-recommendation-purpose">
      <summary>
        <span>
          <strong>Project purpose</strong>
          <small>
            {purpose || "Not established"} · {source}
          </small>
        </span>
        <ChevronDown size={14} aria-hidden="true" />
      </summary>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          setSaving(true);
          setSaveError(null);
          void onSave({
            schemaVersion: 1,
            purpose: purpose.trim(),
            activity: activity.trim(),
            domain: domain.trim(),
            requiredCapabilities: split(capabilities),
            requestedOutputs: split(outputs),
            excludedCapabilities: split(excluded),
          })
            .catch((error) =>
              setSaveError(
                error instanceof Error ? error.message : String(error),
              ),
            )
            .finally(() => setSaving(false));
        }}
      >
        <label>
          <span>Purpose</span>
          <textarea
            value={purpose}
            onChange={(event) => setPurpose(event.target.value)}
            maxLength={500}
            rows={2}
            placeholder="What is this project trying to accomplish?"
          />
        </label>
        <div className="project-recommendation-purpose-grid">
          <label>
            <span>Activity</span>
            <input
              value={activity}
              onChange={(event) => setActivity(event.target.value)}
              maxLength={80}
              placeholder="analysis or software-development"
            />
          </label>
          <label>
            <span>Domain</span>
            <input
              value={domain}
              onChange={(event) => setDomain(event.target.value)}
              maxLength={80}
              placeholder="veterinary-imaging"
            />
          </label>
        </div>
        <label>
          <span>Required capabilities</span>
          <input
            value={capabilities}
            onChange={(event) => setCapabilities(event.target.value)}
            placeholder="radiograph-review, evidence-synthesis"
          />
        </label>
        <label>
          <span>Requested outputs</span>
          <input
            value={outputs}
            onChange={(event) => setOutputs(event.target.value)}
            placeholder="PDF report, website"
          />
        </label>
        <label>
          <span>Excluded capabilities</span>
          <input
            value={excluded}
            onChange={(event) => setExcluded(event.target.value)}
            placeholder="image-generation"
          />
        </label>
        {saveError && (
          <p className="project-recommendations-error" role="alert">
            {saveError}
          </p>
        )}
        <footer>
          <button
            className="button button-primary"
            type="submit"
            disabled={busy || saving}
          >
            {saving ? "Saving…" : "Save and rescan"}
          </button>
          {context.provenance === "user-confirmed" && (
            <button
              className="button button-secondary"
              type="button"
              disabled={busy || saving}
              onClick={() => {
                setSaving(true);
                setSaveError(null);
                void onClear()
                  .catch((error) =>
                    setSaveError(
                      error instanceof Error ? error.message : String(error),
                    ),
                  )
                  .finally(() => setSaving(false));
              }}
            >
              Use inferred purpose
            </button>
          )}
        </footer>
      </form>
    </details>
  );
}

function RecommendationDiagnostics({
  kind,
  report,
  onManageSources,
}: {
  kind: "skill" | "agent";
  report: ProjectRecommendationReport;
  onManageSources?: () => void;
}) {
  const conflicts = kind === "skill" ? (report.conflicts ?? []) : [];
  const routineExclusionCodes = new Set([
    "already-present",
    "equivalent-candidate",
    "conflicting-variants",
  ]);
  const exclusions = (report.excluded ?? []).filter(
    (item) => item.kind === kind && !routineExclusionCodes.has(item.reasonCode),
  );
  const exclusionGroups = [
    ...exclusions
      .reduce((groups, item) => {
        const current = groups.get(item.reasonCode) ?? {
          reasonCode: item.reasonCode,
          reason: item.reason,
          names: [] as string[],
        };
        current.names.push(item.name);
        groups.set(item.reasonCode, current);
        return groups;
      }, new Map<string, { reasonCode: string; reason: string; names: string[] }>())
      .values(),
  ];
  const rootResults = report.scanRootResults ?? [];
  const truncatedRoots = rootResults.filter((result) => result.truncated);
  const broadScanRoots =
    kind === "skill"
      ? report.scanRoots.filter(
          (root) =>
            !/[/\\]skills[/\\]?$/i.test(root) &&
            !/[/\\]global-library[/\\]?$/i.test(root),
        )
      : [];
  const rootWarnings = new Set(
    rootResults.flatMap((result) => result.warnings),
  );
  const standaloneWarnings =
    kind === "skill"
      ? report.warnings.filter((warning) => !rootWarnings.has(warning))
      : [];
  const libraryScanIncomplete =
    kind === "skill" &&
    (report.libraryScanTruncated ??
      (report.truncated && report.projectScanTruncated === undefined));
  const projectScanIncomplete =
    report.projectScanTruncated ??
    (report.truncated && report.libraryScanTruncated === undefined);
  const hasDiagnostics =
    conflicts.length > 0 ||
    broadScanRoots.length > 0 ||
    standaloneWarnings.length > 0 ||
    truncatedRoots.length > 0 ||
    libraryScanIncomplete ||
    projectScanIncomplete ||
    exclusions.length > 0;

  if (!hasDiagnostics) return null;

  const summary = [
    conflicts.length > 0
      ? `${conflicts.length} ambiguous skill${conflicts.length === 1 ? "" : "s"} excluded`
      : null,
    libraryScanIncomplete || projectScanIncomplete ? "Scan incomplete" : null,
    standaloneWarnings.length > 0
      ? `${standaloneWarnings.length} other warning${standaloneWarnings.length === 1 ? "" : "s"}`
      : null,
    exclusions.length > 0
      ? `${exclusions.length} candidate${exclusions.length === 1 ? "" : "s"} not recommended`
      : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <details className="project-recommendation-diagnostics">
      <summary>
        <span className="project-recommendation-diagnostics-icon">
          <AlertTriangle size={14} aria-hidden="true" />
        </span>
        <span>
          <strong>Review scan details</strong>
          <small>{summary}</small>
        </span>
        <ChevronDown size={14} aria-hidden="true" />
      </summary>
      <div className="project-recommendation-diagnostics-body">
        <p>
          These details describe scan coverage and why candidates were excluded.
          Review stale or incomplete results before adding anything.
        </p>

        {exclusions.length > 0 && (
          <section>
            <h4>Could not determine relevance</h4>
            <ul className="project-recommendation-warning-list">
              {exclusionGroups.map((group) => (
                <li key={group.reasonCode}>
                  <strong>
                    {group.names.length} candidate
                    {group.names.length === 1 ? "" : "s"}
                  </strong>
                  : {group.reason} {group.names.slice(0, 5).join(", ")}
                  {group.names.length > 5
                    ? ` and ${group.names.length - 5} more`
                    : ""}
                </li>
              ))}
            </ul>
          </section>
        )}

        {conflicts.length > 0 && (
          <section>
            <h4>Ambiguous skills</h4>
            <p>
              Different contents were found under the same skill name, so none
              of those copies was recommended.
            </p>
            <ul className="project-recommendation-conflicts">
              {conflicts.map((conflict) => (
                <li key={conflict.name}>
                  <strong>{conflict.name}</strong>
                  <small>
                    {conflict.variants.length} conflicting version
                    {conflict.variants.length === 1 ? "" : "s"}
                  </small>
                  <ul>
                    {conflict.variants.map((variant) => (
                      <li key={`${variant.sourcePath}:${variant.fingerprint}`}>
                        <code title={variant.sourcePath}>
                          {variant.sourcePath}
                        </code>
                        <span>Content {variant.fingerprint.slice(0, 10)}</span>
                      </li>
                    ))}
                  </ul>
                </li>
              ))}
            </ul>
          </section>
        )}

        {broadScanRoots.length > 0 && (
          <section>
            <h4>Broad scan sources</h4>
            <p>
              These folders can pull skills from unrelated projects, archives,
              or worktrees. Replace them with the specific skills folders you
              actually use.
            </p>
            <ul className="project-recommendation-scan-roots">
              {broadScanRoots.map((root) => (
                <li key={root}>
                  <code title={root}>{root}</code>
                  <span>Review source</span>
                </li>
              ))}
            </ul>
          </section>
        )}

        {(libraryScanIncomplete || projectScanIncomplete) && (
          <section>
            <h4>Incomplete scan</h4>
            {truncatedRoots.length > 0 ? (
              <ul className="project-recommendation-scan-roots">
                {truncatedRoots.map((result) => (
                  <li key={result.root}>
                    <code title={result.root}>{result.root}</code>
                    <span>
                      Stopped after {result.scannedDirectories.toLocaleString()}{" "}
                      folders
                      {result.candidateCount > 0
                        ? ` and ${result.candidateCount.toLocaleString()} candidates`
                        : ""}
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p>
                The bounded project scan stopped at a safety limit. Suggestions
                use the evidence collected before that point.
              </p>
            )}
          </section>
        )}

        {standaloneWarnings.length > 0 && (
          <section>
            <h4>Other scan notes</h4>
            <ul className="project-recommendation-warning-list">
              {standaloneWarnings.map((warning) => (
                <li key={warning}>{warning}</li>
              ))}
            </ul>
          </section>
        )}

        {onManageSources &&
          (conflicts.length > 0 ||
            broadScanRoots.length > 0 ||
            libraryScanIncomplete) && (
            <footer>
              <span>
                Narrow scan folders or remove obsolete copies to include more
                skills next time.
              </span>
              <button
                className="button button-secondary"
                type="button"
                onClick={onManageSources}
              >
                Manage scan sources
              </button>
            </footer>
          )}
      </div>
    </details>
  );
}
