import { profileStorage } from "../modules/core/profile-storage";
import { QualityPanel } from "./QualityPanel";
import { useEffect, useRef, useState } from "react";
import { Check, FileDiff, LoaderCircle, ShieldCheck, X } from "lucide-react";
import type {
  ContextSelection,
  EfficiencyReceipts,
  PendingApproval,
  RepositoryDiff,
  RepositoryStatus,
  RoutingDecision,
  TokenUsage,
} from "../modules/core/types";
import { formatUsdMicros } from "../modules/efficiency/format";
import { compactNumber } from "../modules/telemetry/format";
import { ContextPanel } from "./ContextPanel";
import { EfficiencyPanel, type EfficiencyScope } from "./EfficiencyPanel";
import { InspectorSection } from "./InspectorSection";
import {
  RepositoryPanel,
  type RepositoryActionRequest,
} from "./RepositoryPanel";
import { StackResizeHandle } from "./StackResizeHandle";

export type InspectorMode = "run" | "repository";

type InspectorSectionId = "approval" | "efficiency" | "context" | "changes";

const INSPECTOR_SECTIONS_STORAGE_KEY = "cnerd:inspector-expanded-sections";
const INSPECTOR_RUN_SPLIT_STORAGE_KEY = "cnerd:inspector-run-split";
const DEFAULT_RUN_SPLIT = 50;
const MIN_RUN_SPLIT = 22;
const MAX_RUN_SPLIT = 72;
const APPROVAL_ARM_DELAY_MS = 500;
const DEFAULT_EXPANDED_SECTIONS: Record<InspectorSectionId, boolean> = {
  approval: true,
  efficiency: true,
  context: true,
  changes: true,
};

interface InspectorProps {
  qualityRunId?: string | null;
  qualityRefreshKey?: string | number;
  mode: InspectorMode;
  projectName: string;
  diff: string;
  pendingApproval: PendingApproval | null;
  /**
   * Identifies who presented the approval (for example session and run).
   * Request ids are only unique per provider connection, so the card key and
   * its re-arm delay combine this scope with the request id.
   */
  approvalScope?: string | null;
  usage: TokenUsage | null;
  efficiencyReceipts: EfficiencyReceipts | null;
  previewDecision: RoutingDecision | null;
  efficiencyPreviewActive: boolean;
  approvalBusy: boolean;
  approvalFocusRequest: number;
  autoSafeEnabled?: boolean;
  autoSafeAvailable?: boolean;
  autoSafeBusy?: boolean;
  contextSelection: ContextSelection | null;
  contextBusy: boolean;
  contextError: string | null;
  contextIsAudit: boolean;
  hasContextPrompt: boolean;
  contextHistoryMissing: boolean;
  decisionCount: number;
  contextRefreshDisabled: boolean;
  repositoryStatus: RepositoryStatus | null;
  repositoryTargetKey?: string;
  repositoryDiff: RepositoryDiff | null;
  repositorySelectedPath: string | null;
  repositoryLoading: boolean;
  repositoryBusy: boolean;
  repositoryError: string | null;
  repositoryNotice: string | null;
  repositoryActionRequest: RepositoryActionRequest | null;
  onModeChange: (mode: InspectorMode) => void;
  onRefreshRepository: () => void;
  onSelectRepositoryPath: (path: string) => void;
  onCommitRepository: (paths: string[], message: string) => Promise<boolean>;
  onPullRepository: () => Promise<boolean>;
  onPushRepository: () => Promise<boolean>;
  /** Resolve exactly the request that was on screen when the user clicked. */
  onResolveApproval: (
    decision: "accept" | "decline",
    requestId: string | number,
  ) => void;
  onAutoSafeEnabledChange?: (enabled: boolean) => void;
  onRefreshContext: () => void;
  onManageDecisions: () => void;
}

export function Inspector({
  qualityRunId = null,
  qualityRefreshKey,
  mode,
  projectName,
  diff,
  pendingApproval,
  approvalScope = null,
  usage,
  efficiencyReceipts,
  previewDecision,
  efficiencyPreviewActive,
  approvalBusy,
  approvalFocusRequest,
  autoSafeEnabled = false,
  autoSafeAvailable = false,
  autoSafeBusy = false,
  contextSelection,
  contextBusy,
  contextError,
  contextIsAudit,
  hasContextPrompt,
  contextHistoryMissing,
  decisionCount,
  contextRefreshDisabled,
  repositoryStatus,
  repositoryTargetKey = projectName,
  repositoryDiff,
  repositorySelectedPath,
  repositoryLoading,
  repositoryBusy,
  repositoryError,
  repositoryNotice,
  repositoryActionRequest,
  onModeChange,
  onRefreshRepository,
  onSelectRepositoryPath,
  onCommitRepository,
  onPullRepository,
  onPushRepository,
  onResolveApproval,
  onAutoSafeEnabledChange = () => undefined,
  onRefreshContext,
  onManageDecisions,
}: InspectorProps) {
  const [efficiencyScope, setEfficiencyScope] =
    useState<EfficiencyScope>("run");
  const [expandedSections, setExpandedSections] =
    useState(loadExpandedSections);
  const [runSplit, setRunSplit] = useState(() =>
    loadStoredSplit(
      INSPECTOR_RUN_SPLIT_STORAGE_KEY,
      DEFAULT_RUN_SPLIT,
      MIN_RUN_SPLIT,
      MAX_RUN_SPLIT,
    ),
  );
  const previousApproval = useRef(pendingApproval);
  const approvalCardRef = useRef<HTMLDivElement>(null);
  const approvalKey = pendingApproval
    ? JSON.stringify([approvalScope, pendingApproval.requestId])
    : null;
  // A new request must not inherit a click aimed at the previous one: keep
  // the buttons disabled briefly whenever the displayed request changes.
  const [armedApprovalKey, setArmedApprovalKey] = useState<string | null>(null);
  useEffect(() => {
    if (approvalKey === null) {
      // Forget the armed request once nothing is pending, so a later request
      // that reuses the same key still waits for the delay.
      setArmedApprovalKey(null);
      return;
    }
    const timer = window.setTimeout(
      () => setArmedApprovalKey(approvalKey),
      APPROVAL_ARM_DELAY_MS,
    );
    return () => window.clearTimeout(timer);
  }, [approvalKey]);
  const approvalArmed =
    approvalKey !== null && armedApprovalKey === approvalKey;

  useEffect(() => {
    profileStorage.setItem(
      INSPECTOR_SECTIONS_STORAGE_KEY,
      JSON.stringify(expandedSections),
    );
  }, [expandedSections]);

  useEffect(() => {
    profileStorage.setItem(
      INSPECTOR_RUN_SPLIT_STORAGE_KEY,
      String(Math.round(runSplit)),
    );
  }, [runSplit]);

  useEffect(() => {
    if (pendingApproval && !previousApproval.current) {
      setExpandedSections((current) => ({ ...current, approval: true }));
    }
    previousApproval.current = pendingApproval;
  }, [pendingApproval]);

  useEffect(() => {
    if (!pendingApproval || approvalFocusRequest === 0) return;
    setExpandedSections((current) =>
      current.approval ? current : { ...current, approval: true },
    );
  }, [approvalFocusRequest, pendingApproval]);

  useEffect(() => {
    if (
      !pendingApproval ||
      approvalFocusRequest === 0 ||
      !expandedSections.approval
    )
      return;
    const approvalCard = approvalCardRef.current;
    approvalCard?.scrollIntoView?.({ block: "nearest" });
    approvalCard?.focus({ preventScroll: true });
  }, [approvalFocusRequest, expandedSections.approval, pendingApproval]);

  const toggleSection = (section: InspectorSectionId) => {
    setExpandedSections((current) => ({
      ...current,
      [section]: !current[section],
    }));
  };
  const selectedReceipt = efficiencyReceipts
    ? efficiencyScope === "run"
      ? efficiencyReceipts.run
      : efficiencyReceipts[efficiencyScope]
    : null;
  const selectedSavings = selectedReceipt?.headlineSavingsUsdMicros;
  const selectedTokens =
    efficiencyScope === "run" && efficiencyPreviewActive
      ? null
      : (selectedReceipt?.totalTokens ??
        (efficiencyScope === "run" && usage
          ? usage.totalTokens || usage.inputTokens + usage.outputTokens
          : null));
  const runSectionsAreSplit =
    expandedSections.changes &&
    (expandedSections.approval ||
      expandedSections.efficiency ||
      expandedSections.context);
  return (
    <aside
      id="workspace-inspector"
      className="inspector"
      aria-label="Session and repository inspector"
    >
      {mode === "run" && (
        <QualityPanel runId={qualityRunId} refreshKey={qualityRefreshKey} />
      )}
      <div
        className="inspector-scope-tabs"
        role="tablist"
        aria-label="Inspector scope"
      >
        <button
          type="button"
          role="tab"
          aria-selected={mode === "run"}
          className={mode === "run" ? "is-active" : ""}
          onClick={() => onModeChange("run")}
        >
          Session
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === "repository"}
          className={mode === "repository" ? "is-active" : ""}
          onClick={() => onModeChange("repository")}
        >
          Repository
          {repositoryStatus?.dirty && (
            <span className="inspector-tab-count">
              {repositoryStatus.changedFileCount}
            </span>
          )}
        </button>
      </div>

      {mode === "repository" ? (
        <RepositoryPanel
          key={repositoryTargetKey}
          projectName={projectName}
          status={repositoryStatus}
          selectedPath={repositorySelectedPath}
          selectedDiff={repositoryDiff}
          loading={repositoryLoading}
          busy={repositoryBusy}
          error={repositoryError}
          notice={repositoryNotice}
          actionRequest={repositoryActionRequest}
          onRefresh={onRefreshRepository}
          onSelectPath={onSelectRepositoryPath}
          onCommit={onCommitRepository}
          onPull={onPullRepository}
          onPush={onPushRepository}
        />
      ) : (
        <div className="inspector-run-layout">
          <div
            className={`inspector-run-overview${runSectionsAreSplit ? " is-split" : ""}${expandedSections.changes ? "" : " is-fill"}`}
            style={
              runSectionsAreSplit ? { flexBasis: `${runSplit}%` } : undefined
            }
          >
            <InspectorSection
              id="inspector-approval"
              label="Approval"
              icon={<ShieldCheck size={16} aria-hidden="true" />}
              expanded={expandedSections.approval}
              className={`approval-section${pendingApproval ? "" : " is-clear"}`}
              onToggle={() => toggleSection("approval")}
              trailing={
                <span className="approval-heading-controls">
                  <label
                    className="inspector-auto-safe-control"
                    title={
                      autoSafeAvailable
                        ? "Automatically approves eligible low-risk actions for this session."
                        : "Auto-safe approvals are available for Codex sessions."
                    }
                  >
                    <input
                      type="checkbox"
                      checked={autoSafeEnabled}
                      disabled={!autoSafeAvailable || autoSafeBusy}
                      onChange={(event) =>
                        onAutoSafeEnabledChange(event.currentTarget.checked)
                      }
                    />
                    Auto-safe
                  </label>
                  {pendingApproval && (
                    <span
                      className="attention-dot"
                      aria-label="Approval required"
                    />
                  )}
                </span>
              }
            >
              {autoSafeAvailable && autoSafeEnabled && (
                <p className="approval-mode-note">
                  Low-risk local actions only. Network, shell, destructive, and
                  external-write requests still need review.
                </p>
              )}
              {pendingApproval ? (
                <div
                  key={approvalKey}
                  ref={approvalCardRef}
                  className="approval-card"
                  role="region"
                  aria-label={`Pending approval: ${pendingApproval.title}`}
                  tabIndex={-1}
                >
                  <div className="approval-eyebrow">Codex is waiting</div>
                  <h2>{pendingApproval.title}</h2>
                  <p>{pendingApproval.summary}</p>
                  {pendingApproval.autoApprovalRefusal && (
                    <p className="approval-auto-refusal">
                      Not auto-approved: {pendingApproval.autoApprovalRefusal}
                    </p>
                  )}
                  {pendingApproval.command && (
                    <pre className="command-preview">
                      <code>{pendingApproval.command}</code>
                    </pre>
                  )}
                  {pendingApproval.cwd && (
                    <div className="approval-path" title={pendingApproval.cwd}>
                      {pendingApproval.cwd}
                    </div>
                  )}
                  <div className="approval-actions">
                    <button
                      className="button button-secondary button-reject"
                      type="button"
                      onClick={() =>
                        onResolveApproval("decline", pendingApproval.requestId)
                      }
                      disabled={approvalBusy || !approvalArmed}
                    >
                      <X size={15} />
                      Reject
                    </button>
                    <button
                      className="button button-primary"
                      type="button"
                      onClick={() =>
                        onResolveApproval("accept", pendingApproval.requestId)
                      }
                      disabled={approvalBusy || !approvalArmed}
                    >
                      {approvalBusy ? (
                        <LoaderCircle className="is-spinning" size={15} />
                      ) : (
                        <Check size={15} />
                      )}
                      Approve once
                    </button>
                  </div>
                </div>
              ) : (
                <div className="inspector-empty compact-empty">
                  <ShieldCheck size={18} aria-hidden="true" />
                  <span>No action needs approval.</span>
                </div>
              )}
            </InspectorSection>

            <EfficiencyPanel
              receipts={efficiencyReceipts}
              previewDecision={previewDecision}
              previewContext={contextSelection}
              previewActive={efficiencyPreviewActive}
              scope={efficiencyScope}
              expanded={expandedSections.efficiency}
              onScopeChange={setEfficiencyScope}
              onToggle={() => toggleSection("efficiency")}
            />

            <ContextPanel
              selection={contextSelection}
              busy={contextBusy}
              error={contextError}
              isAudit={contextIsAudit}
              hasTaskPrompt={hasContextPrompt}
              historyMissing={contextHistoryMissing}
              decisionCount={decisionCount}
              refreshDisabled={contextRefreshDisabled}
              expanded={expandedSections.context}
              onManageDecisions={onManageDecisions}
              onRefresh={onRefreshContext}
              onToggle={() => toggleSection("context")}
            />
          </div>

          {runSectionsAreSplit && (
            <StackResizeHandle
              label="Resize current run overview and turn changes"
              value={runSplit}
              min={MIN_RUN_SPLIT}
              max={MAX_RUN_SPLIT}
              defaultValue={DEFAULT_RUN_SPLIT}
              onResize={setRunSplit}
            />
          )}

          <InspectorSection
            id="inspector-changes"
            label="Turn changes"
            icon={<FileDiff size={16} aria-hidden="true" />}
            expanded={expandedSections.changes}
            className="diff-section"
            onToggle={() => toggleSection("changes")}
            trailing={
              diff ? <span className="section-count">Updated</span> : null
            }
          >
            {diff ? (
              <pre className="diff-view" aria-label="Aggregated file diff">
                <code>
                  {diff.split("\n").map((line, index) => (
                    <span
                      className={diffLineClass(line)}
                      key={`${index}-${line.slice(0, 12)}`}
                    >
                      {line || " "}
                      {"\n"}
                    </span>
                  ))}
                </code>
              </pre>
            ) : (
              <div className="inspector-empty diff-empty">
                <FileDiff size={22} aria-hidden="true" />
                <span>No file changes yet</span>
                <small>The current turn’s unified diff will appear here.</small>
              </div>
            )}
          </InspectorSection>

          <section
            className="usage-strip efficiency-strip"
            aria-label={`${efficiencyScope} efficiency receipt`}
          >
            <div>
              <span>Cost</span>
              <strong>
                {efficiencyScope === "run" && efficiencyPreviewActive
                  ? "—"
                  : formatUsdMicros(selectedReceipt?.estimatedCostUsdMicros)}
              </strong>
            </div>
            <div>
              <span>
                {selectedSavings !== null &&
                selectedSavings !== undefined &&
                selectedSavings < 0
                  ? "Premium"
                  : "Saved"}
              </span>
              <strong>{formatUsdMicros(selectedSavings)}</strong>
            </div>
            <div>
              <span>Tokens</span>
              <strong>{compactNumber(selectedTokens)}</strong>
            </div>
          </section>
        </div>
      )}
    </aside>
  );
}

function loadStoredSplit(
  key: string,
  fallback: number,
  min: number,
  max: number,
) {
  const stored = Number(profileStorage.getItem(key));
  return Number.isFinite(stored) && stored >= min && stored <= max
    ? stored
    : fallback;
}

function loadExpandedSections(): Record<InspectorSectionId, boolean> {
  try {
    const stored = JSON.parse(
      profileStorage.getItem(INSPECTOR_SECTIONS_STORAGE_KEY) ?? "{}",
    ) as Partial<Record<InspectorSectionId, unknown>>;
    return {
      approval: typeof stored.approval === "boolean" ? stored.approval : true,
      efficiency:
        typeof stored.efficiency === "boolean" ? stored.efficiency : true,
      context: typeof stored.context === "boolean" ? stored.context : true,
      changes: typeof stored.changes === "boolean" ? stored.changes : true,
    };
  } catch {
    return { ...DEFAULT_EXPANDED_SECTIONS };
  }
}

function diffLineClass(line: string): string {
  if (line.startsWith("+++ ") || line.startsWith("--- ")) return "diff-file";
  if (line.startsWith("@@")) return "diff-hunk";
  if (line.startsWith("+")) return "diff-add";
  if (line.startsWith("-")) return "diff-remove";
  return "diff-context";
}
