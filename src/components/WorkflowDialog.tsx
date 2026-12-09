import { ExternalWebLink } from "./ExternalWebLink";
import { isWebUrl } from "../modules/core/web-url";
import { invoke } from "@tauri-apps/api/core";
import { QualityPanel } from "./QualityPanel";
import { FormEvent, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  BookOpen,
  Check,
  CheckCircle2,
  Circle,
  CircleStop,
  Clock3,
  Download,
  Copy,
  Database,
  FileText,
  LoaderCircle,
  Play,
  RotateCcw,
  Route,
  ShieldCheck,
  Trash2,
  Users,
} from "lucide-react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import type {
  CollaborationRun,
  DeliveryWorkflow,
  Environment,
  OpenInMeReaderResult,
  WorkflowStep,
  WorkflowTemplate,
} from "../modules/core/types";

interface WorkflowDialogProps {
  projectName: string;
  workflows: DeliveryWorkflow[];
  templates?: WorkflowTemplate[];
  collaborationRuns?: CollaborationRun[];
  initialCollaborationId?: string | null;
  initialCollaborationView?: "analysis" | "details";
  initialArtifactId?: string | null;
  environments?: Environment[];
  busy: boolean;
  runtimeBusy: boolean;
  readOnly?: boolean;
  machineReadOnly?: boolean;
  error: string | null;
  onClose: () => void;
  onCreate: (
    objective: string,
    retryLimit: number,
    environmentId?: string | null,
  ) => Promise<boolean>;
  onStart: (step: WorkflowStep) => Promise<void>;
  onApprove: (step: WorkflowStep, handoff: string) => Promise<boolean>;
  onAutoContinueChange?: (
    step: WorkflowStep,
    enabled: boolean,
  ) => Promise<void>;
  onRetry: (step: WorkflowStep) => Promise<void>;
  onCancel: (workflow: DeliveryWorkflow) => Promise<void>;
  onDelete: (workflow: DeliveryWorkflow) => Promise<void>;
  onOpenCollaborate?: () => void;
  onSelectFinalizer?: (runId: string, participantId: string) => Promise<void>;
  onSelectWriter?: (runId: string, participantId: string) => Promise<void>;
  onRetryParticipant?: (runId: string, participantId: string) => Promise<void>;
  onOpenSession?: (sessionId: string) => void;
  onExportCollaboration?: (run: CollaborationRun) => Promise<void>;
  onStartFollowUp?: (run: CollaborationRun) => void;
  onAddToProjectMemory?: (run: CollaborationRun) => void;
  onRevealMarkdown?: (run: CollaborationRun) => void;
  onOpenInMeReader?: (
    run: CollaborationRun,
    enablePortableMemory: boolean,
  ) => Promise<OpenInMeReaderResult>;
  onOpenMeReaderWebsite?: () => Promise<void>;
  onRetryPortableSave?: (
    run: CollaborationRun,
    repair: boolean,
  ) => Promise<void>;
}

const STEP_STATE_LABELS: Record<string, string> = {
  blocked: "Blocked",
  ready: "Ready",
  running: "Running",
  awaiting_checkpoint: "Checkpoint",
  completed: "Approved",
  failed: "Failed",
  ended: "Cancelled",
};

export function WorkflowDialog({
  projectName,
  workflows,
  templates = [],
  collaborationRuns = [],
  initialCollaborationId = null,
  initialCollaborationView = "analysis",
  initialArtifactId = null,
  environments = [],
  busy,
  runtimeBusy,
  readOnly = false,
  machineReadOnly = false,
  error,
  onClose,
  onCreate,
  onStart,
  onApprove,
  onAutoContinueChange = async () => undefined,
  onRetry,
  onCancel,
  onDelete,
  onOpenCollaborate = () => undefined,
  onSelectFinalizer = async () => undefined,
  onSelectWriter = async () => undefined,
  onRetryParticipant = async () => undefined,
  onOpenSession = () => undefined,
  onExportCollaboration = async () => undefined,
  onStartFollowUp = () => undefined,
  onAddToProjectMemory = () => undefined,
  onRevealMarkdown = () => undefined,
  onOpenInMeReader = async () => ({ status: "failed", reason: null }),
  onOpenMeReaderWebsite = async () => undefined,
  onRetryPortableSave = async () => undefined,
}: WorkflowDialogProps) {
  const activeWorkflow = workflows.find(
    (workflow) => workflow.state === "active",
  );
  const [qualityError, setQualityError] = useState("");
  const [selectedWorkflowId, setSelectedWorkflowId] = useState<string | null>(
    activeWorkflow?.id ?? workflows[0]?.id ?? null,
  );
  const initialCollaboration =
    collaborationRuns.find(
      (run) => !["completed", "cancelled"].includes(run.state),
    ) ?? collaborationRuns[0];
  const [selectedCollaborationId, setSelectedCollaborationId] = useState<
    string | null
  >(initialCollaborationId ?? initialCollaboration?.id ?? null);
  const [collaborationView, setCollaborationView] = useState<
    "analysis" | "details"
  >(initialCollaborationView);
  const [environmentId, setEnvironmentId] = useState(
    () =>
      environments.find(
        (environment) =>
          environment.kind === "primary" && environment.state === "ready",
      )?.id ??
      environments.find((environment) => environment.state === "ready")?.id ??
      "",
  );
  const [objective, setObjective] = useState("");
  const [retryLimit, setRetryLimit] = useState(1);
  const [handoffs, setHandoffs] = useState<Record<string, string>>({});
  const [confirmAction, setConfirmAction] = useState<
    "cancel" | "delete" | null
  >(null);
  const [meReaderPrompt, setMeReaderPrompt] = useState<{
    kind: "enableMemory" | "notInstalled";
    run: CollaborationRun;
  } | null>(null);
  const [meReaderBusy, setMeReaderBusy] = useState(false);
  const [meReaderError, setMeReaderError] = useState<string | null>(null);
  const [meReaderWebsiteOpened, setMeReaderWebsiteOpened] = useState(false);
  const [selectedStepId, setSelectedStepId] = useState<string | null>(null);
  const previousActiveWorkflowId = useRef(activeWorkflow?.id ?? null);

  useEffect(() => {
    const currentStillExists = workflows.some(
      (workflow) => workflow.id === selectedWorkflowId,
    );
    const isNewActiveWorkflow =
      !!activeWorkflow &&
      previousActiveWorkflowId.current !== activeWorkflow.id;
    if (isNewActiveWorkflow) setSelectedWorkflowId(activeWorkflow.id);
    else if (!currentStillExists)
      setSelectedWorkflowId(workflows[0]?.id ?? null);
    previousActiveWorkflowId.current = activeWorkflow?.id ?? null;
  }, [activeWorkflow, selectedWorkflowId, workflows]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key !== "Escape" || busy || meReaderBusy) return;
      if (meReaderPrompt) {
        setMeReaderPrompt(null);
        setMeReaderError(null);
        setMeReaderWebsiteOpened(false);
      } else {
        onClose();
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [busy, meReaderBusy, meReaderPrompt, onClose]);

  useEffect(() => {
    setConfirmAction(null);
  }, [selectedWorkflowId]);

  const selectedWorkflow = useMemo(
    () =>
      workflows.find((workflow) => workflow.id === selectedWorkflowId) ??
      activeWorkflow ??
      workflows[0] ??
      null,
    [activeWorkflow, selectedWorkflowId, workflows],
  );

  const completedStages =
    selectedWorkflow?.steps.filter((step) => step.state === "completed")
      .length ?? 0;
  const selectedWorkflowHasRunningStep =
    selectedWorkflow?.steps.some((step) => step.state === "running") ?? false;
  const selectedStep =
    selectedWorkflow?.steps.find((step) => step.id === selectedStepId) ??
    selectedWorkflow?.steps.find((step) =>
      ["running", "awaiting_checkpoint", "ready"].includes(step.state),
    ) ??
    selectedWorkflow?.steps[0] ??
    null;
  const activeCollaboration = selectedCollaborationId
    ? (collaborationRuns.find((run) => run.id === selectedCollaborationId) ??
      null)
    : null;

  useEffect(() => {
    if (
      selectedCollaborationId &&
      !collaborationRuns.some((run) => run.id === selectedCollaborationId)
    ) {
      setSelectedCollaborationId(collaborationRuns[0]?.id ?? null);
    }
  }, [collaborationRuns, selectedCollaborationId]);

  useEffect(() => {
    if (!initialCollaborationId) return;
    setSelectedCollaborationId(initialCollaborationId);
    setCollaborationView(initialCollaborationView);
  }, [initialCollaborationId, initialCollaborationView]);

  useEffect(() => {
    if (environmentId || environments.length === 0) return;
    setEnvironmentId(
      environments.find(
        (environment) =>
          environment.kind === "primary" && environment.state === "ready",
      )?.id ??
        environments.find((environment) => environment.state === "ready")?.id ??
        "",
    );
  }, [environmentId, environments]);

  async function handleCreate(event: FormEvent) {
    event.preventDefault();
    const created = await onCreate(
      objective,
      retryLimit,
      environmentId || null,
    );
    if (created) setObjective("");
  }

  async function handleApprove(step: WorkflowStep) {
    const approved = await onApprove(step, handoffs[step.id] ?? "");
    if (approved) {
      setHandoffs((current) => ({ ...current, [step.id]: "" }));
    }
  }

  async function handleCancelWorkflow(workflow: DeliveryWorkflow) {
    await onCancel(workflow);
    setConfirmAction(null);
  }

  async function handleDeleteWorkflow(workflow: DeliveryWorkflow) {
    await onDelete(workflow);
    setConfirmAction(null);
  }

  async function handleOpenInMeReader(
    run: CollaborationRun,
    enablePortableMemory = false,
  ) {
    if (run.portableState === "disabled" && !enablePortableMemory) {
      setMeReaderError(null);
      setMeReaderWebsiteOpened(false);
      setMeReaderPrompt({ kind: "enableMemory", run });
      return;
    }
    if (run.portableState !== "ready" && !enablePortableMemory) {
      setMeReaderError(
        "Finish saving the portable Markdown result before opening it in meReader.",
      );
      return;
    }
    try {
      setMeReaderBusy(true);
      setMeReaderError(null);
      const result = await onOpenInMeReader(run, enablePortableMemory);
      if (result.status === "notInstalled") {
        setMeReaderWebsiteOpened(false);
        setMeReaderPrompt({ kind: "notInstalled", run });
        try {
          await onOpenMeReaderWebsite();
          setMeReaderWebsiteOpened(true);
        } catch (websiteError) {
          setMeReaderError(
            `meReader was not found, and meReader.us could not be opened: ${messageFromError(websiteError)}`,
          );
        }
      } else if (result.status === "failed") {
        setMeReaderError(
          result.reason || "The result could not be opened in meReader.",
        );
      } else {
        setMeReaderPrompt(null);
        setMeReaderWebsiteOpened(false);
      }
    } catch (openError) {
      setMeReaderError(messageFromError(openError));
    } finally {
      setMeReaderBusy(false);
    }
  }

  async function handleOpenMeReaderWebsite() {
    try {
      setMeReaderBusy(true);
      setMeReaderError(null);
      setMeReaderWebsiteOpened(false);
      await onOpenMeReaderWebsite();
      setMeReaderWebsiteOpened(true);
    } catch (websiteError) {
      setMeReaderError(
        `meReader.us could not be opened: ${messageFromError(websiteError)}`,
      );
    } finally {
      setMeReaderBusy(false);
    }
  }

  return (
    <div className="workflow-workspace">
      <section
        className="workflow-dialog"
        role="main"
        aria-labelledby="workflow-dialog-title"
      >
        <header className="decision-dialog-header workflow-dialog-header">
          <div className="workflow-screen-heading">
            <button
              className="icon-button workflow-screen-back"
              type="button"
              onClick={onClose}
              disabled={busy}
              aria-label="Back to workspace"
              title="Back to workspace"
            >
              <ArrowLeft size={18} />
            </button>
            <div>
              <span className="workflow-eyebrow">
                {activeCollaboration ? (
                  <Users size={13} />
                ) : (
                  <Route size={13} />
                )}{" "}
                {activeCollaboration
                  ? "Model collaboration"
                  : "Bounded delivery"}
              </span>
              <h2 id="workflow-dialog-title">Workflow</h2>
              <p>
                {activeCollaboration
                  ? `Inspect every model exchange and final team answer for ${projectName}.`
                  : `Architect → Builder → Reviewer → Tester for ${projectName}. Handoffs are manual unless you enable Auto-continue.`}
              </p>
            </div>
          </div>
        </header>

        <div
          className={`workflow-dialog-body${activeCollaboration ? " is-collaboration" : ""}`}
        >
          {activeCollaboration && (
            <div
              className={`collaboration-workspace-content is-${collaborationView}`}
            >
              <div
                className="collaboration-view-tabs"
                role="tablist"
                aria-label="Discussion view"
              >
                <button
                  type="button"
                  role="tab"
                  aria-selected={collaborationView === "analysis"}
                  onClick={() => setCollaborationView("analysis")}
                >
                  Analysis
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={collaborationView === "details"}
                  onClick={() => setCollaborationView("details")}
                >
                  Details
                </button>
              </div>
              {qualityError && <p role="alert">{qualityError}</p>}
              {activeCollaboration.state === "needs-attention" &&
                activeCollaboration.errorSummary?.includes("Quality gate") && (
                  <button
                    type="button"
                    className="button button-primary"
                    disabled={busy}
                    onClick={() => {
                      void invoke("quality_resume_collaboration", {
                        runId: activeCollaboration.id,
                      }).catch((error) => setQualityError(String(error)));
                    }}
                  >
                    Continue after quality checks
                  </button>
                )}
              {collaborationView === "details" && (
                <details>
                  <summary>Quality evidence for participant results</summary>
                  {[
                    ...new Set(
                      activeCollaboration.artifacts
                        .map((a) => a.sourceRunId)
                        .filter((id): id is string => !!id),
                    ),
                  ].map((id) => (
                    <QualityPanel
                      key={id}
                      runId={id}
                      refreshKey={activeCollaboration.state}
                    />
                  ))}
                </details>
              )}
              {collaborationView === "analysis" ? (
                <CollaborationResultReader
                  run={activeCollaboration}
                  artifactId={initialArtifactId}
                  busy={busy}
                  onStartFollowUp={onStartFollowUp}
                  onAddToProjectMemory={onAddToProjectMemory}
                  onRevealMarkdown={onRevealMarkdown}
                  onOpenInMeReader={(run) => handleOpenInMeReader(run)}
                  meReaderBusy={meReaderBusy}
                  meReaderError={meReaderPrompt ? null : meReaderError}
                  onRetryPortableSave={onRetryPortableSave}
                />
              ) : (
                <CollaborationDashboard
                  run={activeCollaboration}
                  busy={busy}
                  machineReadOnly={machineReadOnly}
                  onSelectFinalizer={onSelectFinalizer}
                  onSelectWriter={onSelectWriter}
                  onRetryParticipant={onRetryParticipant}
                  onOpenSession={onOpenSession}
                  onExport={onExportCollaboration}
                  onOpenInMeReader={(run) => handleOpenInMeReader(run)}
                  meReaderBusy={meReaderBusy}
                  meReaderError={meReaderPrompt ? null : meReaderError}
                />
              )}
            </div>
          )}

          {!activeCollaboration && !activeWorkflow && readOnly && (
            <div className="workflow-empty">
              <ShieldCheck size={22} />
              <h3>Software workflow history is read-only</h3>
              <p>
                This project no longer uses the Software Development team, so
                new delivery workflows are disabled.
              </p>
            </div>
          )}

          {!activeCollaboration && !activeWorkflow && !readOnly && (
            <form
              className="workflow-create"
              onSubmit={(event) => void handleCreate(event)}
            >
              <div className="workflow-create-heading">
                <div>
                  <h3>Start a delivery workflow</h3>
                  <p>
                    Each stage gets one bounded task. Choose which handoffs may
                    continue automatically after you create it.
                  </p>
                </div>
                <label>
                  <span>Retries per stage</span>
                  <select
                    value={retryLimit}
                    onChange={(event) =>
                      setRetryLimit(Number(event.currentTarget.value))
                    }
                    disabled={busy}
                  >
                    {[0, 1, 2, 3].map((value) => (
                      <option key={value} value={value}>
                        {value}
                      </option>
                    ))}
                  </select>
                </label>
              </div>
              <label className="workflow-objective-field">
                <span>Environment</span>
                <select
                  value={environmentId}
                  onChange={(event) =>
                    setEnvironmentId(event.currentTarget.value)
                  }
                  disabled={busy}
                  required={environments.length > 0}
                >
                  {environments.length === 0 && (
                    <option value="">
                      Primary checkout · resolved on start
                    </option>
                  )}
                  {environments.map((environment) => (
                    <option
                      key={environment.id}
                      value={environment.id}
                      disabled={environment.state !== "ready"}
                    >
                      {environment.name} · {environment.state}
                    </option>
                  ))}
                </select>
              </label>
              <label className="workflow-objective-field">
                <span>Objective</span>
                <textarea
                  aria-label="Objective"
                  value={objective}
                  onChange={(event) => setObjective(event.currentTarget.value)}
                  maxLength={2000}
                  rows={4}
                  placeholder="Describe the concrete outcome these four stages should deliver."
                  disabled={busy}
                  autoFocus
                />
                <small>{objective.length}/2,000</small>
              </label>
              <div className="workflow-create-actions">
                <span>
                  Native command and file-change approvals remain in effect.
                </span>
                <div className="workflow-create-buttons">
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
                    disabled={busy || objective.trim().length < 3}
                  >
                    {busy ? (
                      <LoaderCircle className="is-spinning" size={15} />
                    ) : (
                      <Route size={15} />
                    )}
                    Create workflow
                  </button>
                </div>
              </div>
            </form>
          )}

          {error && (
            <p className="workflow-error" role="alert">
              <AlertCircle size={14} /> {error}
            </p>
          )}

          {workflows.length + collaborationRuns.length > 0 && (
            <details className="workflow-runs-view">
              <summary>
                Runs <span>{workflows.length + collaborationRuns.length}</span>
              </summary>
              <div className="workflow-run-options" role="list">
                {collaborationRuns.map((run) => (
                  <button
                    key={run.id}
                    type="button"
                    className={
                      run.id === activeCollaboration?.id ? "is-selected" : ""
                    }
                    onClick={() => setSelectedCollaborationId(run.id)}
                    disabled={busy}
                  >
                    Collaboration · {capitalize(run.state)} ·{" "}
                    {formatDate(run.createdAt)} · {truncate(run.objective, 84)}
                  </button>
                ))}
                {workflows.map((workflow) => (
                  <button
                    key={workflow.id}
                    type="button"
                    className={
                      workflow.id === selectedWorkflow?.id ? "is-selected" : ""
                    }
                    onClick={() => {
                      setSelectedCollaborationId(null);
                      setSelectedWorkflowId(workflow.id);
                      setConfirmAction(null);
                    }}
                    disabled={busy}
                  >
                    {workflow.state === "active"
                      ? "Active"
                      : workflowStateLabel(workflow.state)}{" "}
                    · {formatDate(workflow.createdAt)} ·{" "}
                    {truncate(workflow.objective, 84)}
                  </button>
                ))}
              </div>
            </details>
          )}

          {selectedWorkflow && !activeCollaboration && (
            <section className="workflow-detail" aria-label="Workflow stages">
              <div className="workflow-summary">
                <div>
                  <span
                    className={`workflow-state is-${selectedWorkflow.state}`}
                  >
                    {workflowStateLabel(selectedWorkflow.state)}
                  </span>
                  <h3>{selectedWorkflow.objective}</h3>
                  <p>
                    {completedStages} of {selectedWorkflow.steps.length}{" "}
                    checkpoints approved · {selectedWorkflow.retryLimit} retries
                    per stage
                  </p>
                </div>
                <div
                  className="workflow-progress"
                  aria-label={`${completedStages} of ${selectedWorkflow.steps.length} stages approved`}
                >
                  {selectedWorkflow.steps.map((step) => (
                    <span
                      key={step.id}
                      className={`is-${step.state}`}
                      title={`${step.name}: ${STEP_STATE_LABELS[step.state] ?? step.state}`}
                    />
                  ))}
                </div>
              </div>

              <ol className="workflow-phase-rail" aria-label="Workflow phases">
                {selectedWorkflow.steps.map((step) => (
                  <li key={step.id} className="workflow-phase-item">
                    <button
                      type="button"
                      className={`is-${step.state}${selectedStep?.id === step.id ? " is-selected" : ""}`}
                      onClick={() => setSelectedStepId(step.id)}
                    >
                      <span>Stage {step.position + 1}</span>
                      <strong>{step.name}</strong>
                      <small>
                        {STEP_STATE_LABELS[step.state] ?? step.state}
                      </small>
                    </button>
                    {step.position < selectedWorkflow.steps.length - 1 ? (
                      <label
                        className={`workflow-auto-continue${step.autoContinue ? " is-enabled" : ""}`}
                        title={`After ${step.name} finishes successfully, approve its recorded handoff, close its idle session, and start ${selectedWorkflow.steps[step.position + 1]?.name}.`}
                      >
                        <input
                          type="checkbox"
                          aria-label={`Auto-continue from ${step.name} to ${selectedWorkflow.steps[step.position + 1]?.name}`}
                          checked={step.autoContinue}
                          onChange={(event) =>
                            void onAutoContinueChange(
                              step,
                              event.currentTarget.checked,
                            )
                          }
                          disabled={
                            busy ||
                            selectedWorkflow.state !== "active" ||
                            ["completed", "ended"].includes(step.state)
                          }
                        />
                        <span>Auto-continue</span>
                      </label>
                    ) : (
                      <span className="workflow-auto-continue-spacer" />
                    )}
                  </li>
                ))}
              </ol>
              <p className="workflow-auto-continue-help">
                Auto-continue skips only the manual handoff and next-stage
                button. Every agent stage still runs, and native approvals stay
                in effect.
              </p>

              {selectedStep && (
                <ol className="workflow-stage-list">
                  <WorkflowStage
                    key={selectedStep.id}
                    step={selectedStep}
                    retryLimit={selectedWorkflow.retryLimit}
                    busy={busy}
                    runtimeBusy={runtimeBusy}
                    writerBlocked={
                      machineReadOnly && selectedStep.role === "builder"
                    }
                    nextStepName={
                      selectedWorkflow.steps[selectedStep.position + 1]?.name ??
                      null
                    }
                    handoff={handoffs[selectedStep.id] ?? ""}
                    onHandoffChange={(value) =>
                      setHandoffs((current) => ({
                        ...current,
                        [selectedStep.id]: value,
                      }))
                    }
                    onStart={() => void onStart(selectedStep)}
                    onApprove={() => void handleApprove(selectedStep)}
                    onRetry={() => void onRetry(selectedStep)}
                  />
                </ol>
              )}

              {selectedStep?.runId && (
                <QualityPanel
                  runId={selectedStep.runId}
                  refreshKey={selectedStep.state}
                />
              )}
              <footer className="workflow-footer">
                {confirmAction === "cancel" ? (
                  <div className="workflow-action-confirm" role="alert">
                    <span>
                      Cancel this workflow? Pending stages will stop, but every
                      stage, attempt, session link, and handoff will remain in
                      history.
                    </span>
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={() => setConfirmAction(null)}
                      disabled={busy}
                    >
                      Keep workflow
                    </button>
                    <button
                      className="button button-danger"
                      type="button"
                      onClick={() =>
                        void handleCancelWorkflow(selectedWorkflow)
                      }
                      disabled={busy || selectedWorkflowHasRunningStep}
                    >
                      <CircleStop size={14} /> Cancel workflow
                    </button>
                  </div>
                ) : confirmAction === "delete" ? (
                  <div className="workflow-action-confirm" role="alert">
                    <span>
                      Permanently delete this workflow, its stages, attempts,
                      and handoffs? Separate agent sessions and results will
                      remain. This cannot be undone.
                    </span>
                    <button
                      className="button button-secondary"
                      type="button"
                      onClick={() => setConfirmAction(null)}
                      disabled={busy}
                    >
                      Keep workflow
                    </button>
                    <button
                      className="button button-danger"
                      type="button"
                      onClick={() =>
                        void handleDeleteWorkflow(selectedWorkflow)
                      }
                      disabled={busy || selectedWorkflowHasRunningStep}
                    >
                      <Trash2 size={14} /> Delete permanently
                    </button>
                  </div>
                ) : (
                  <>
                    <span>
                      {selectedWorkflowHasRunningStep
                        ? "Stop the running stage before cancelling or deleting this workflow."
                        : selectedWorkflow.state === "active"
                          ? "Cancelling retains the full workflow history."
                          : "Deleting retains separate agent sessions and results."}
                    </span>
                    <div className="workflow-footer-actions">
                      {selectedWorkflow.state === "active" && (
                        <button
                          className="button button-secondary"
                          type="button"
                          onClick={() => setConfirmAction("cancel")}
                          disabled={busy || selectedWorkflowHasRunningStep}
                        >
                          Cancel workflow…
                        </button>
                      )}
                      <button
                        className="button button-secondary"
                        type="button"
                        onClick={() => setConfirmAction("delete")}
                        disabled={busy || selectedWorkflowHasRunningStep}
                      >
                        <Trash2 size={14} /> Delete workflow…
                      </button>
                    </div>
                  </>
                )}
              </footer>
            </section>
          )}

          <section
            className="workflow-launch-strip is-secondary"
            aria-label="Start a separate agent run"
          >
            <div>
              <span className="workflow-eyebrow">
                <Users size={13} /> Separate agent run
              </span>
              <h3>Need work outside this delivery workflow?</h3>
              <p>
                Open the Single or Team Run launcher. This will not continue the
                stages above · {templates.length || 3} templates available.
              </p>
            </div>
            <button
              className="button button-secondary"
              type="button"
              onClick={onOpenCollaborate}
              disabled={busy}
            >
              <Users size={15} /> Start New Agent Run
            </button>
          </section>
        </div>
      </section>
      {meReaderPrompt && (
        <div className="dialog-backdrop mereader-backdrop">
          <section
            className="decision-dialog mereader-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="mereader-dialog-title"
            aria-describedby="mereader-dialog-description"
          >
            <header className="decision-dialog-header">
              <div>
                <span className="workflow-eyebrow">
                  <BookOpen size={13} aria-hidden="true" /> meReader
                </span>
                <h2 id="mereader-dialog-title">
                  {meReaderPrompt.kind === "enableMemory"
                    ? "Create the Markdown copy?"
                    : "Install meReader"}
                </h2>
                <p id="mereader-dialog-description">
                  {meReaderPrompt.kind === "enableMemory"
                    ? "Opening this answer in meReader requires portable Project Memory. CNERD will create a readable collaborative-result.md under CNERD Analysis and verification metadata under .cnerd in this project."
                    : meReaderWebsiteOpened
                      ? "We opened meReader.us in your browser. Install meReader, then return here and choose Open in meReader again. Your Markdown result is already saved."
                      : "meReader is not available on this computer. CNERD will open meReader.us, where you can download it for macOS or Windows."}
                </p>
              </div>
            </header>
            {meReaderPrompt.kind === "notInstalled" &&
              meReaderWebsiteOpened && (
                <p className="mereader-site-status" role="status">
                  <CheckCircle2 size={14} aria-hidden="true" /> meReader.us
                  opened in your default browser.
                </p>
              )}
            {meReaderError && (
              <p className="workflow-error" role="alert">
                <AlertCircle size={14} aria-hidden="true" /> {meReaderError}
              </p>
            )}
            <footer className="mereader-dialog-actions">
              {meReaderPrompt.kind === "notInstalled" && (
                <button
                  className="button button-secondary"
                  type="button"
                  disabled={meReaderBusy}
                  onClick={() => {
                    onRevealMarkdown(meReaderPrompt.run);
                    setMeReaderPrompt(null);
                  }}
                >
                  <FileText size={14} aria-hidden="true" /> Reveal Markdown
                </button>
              )}
              <button
                className="button button-secondary"
                type="button"
                disabled={meReaderBusy}
                onClick={() => {
                  setMeReaderPrompt(null);
                  setMeReaderError(null);
                  setMeReaderWebsiteOpened(false);
                }}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="button"
                autoFocus
                disabled={meReaderBusy}
                onClick={() => {
                  if (meReaderPrompt.kind === "enableMemory") {
                    void handleOpenInMeReader(meReaderPrompt.run, true);
                    return;
                  }
                  void handleOpenMeReaderWebsite();
                }}
              >
                {meReaderBusy && (
                  <LoaderCircle
                    className="is-spinning"
                    size={14}
                    aria-hidden="true"
                  />
                )}
                {meReaderPrompt.kind === "enableMemory"
                  ? "Enable and open"
                  : meReaderWebsiteOpened
                    ? "Open website again"
                    : "Open meReader.us"}
              </button>
            </footer>
          </section>
        </div>
      )}
    </div>
  );
}

function CollaborationResultReader({
  run,
  artifactId,
  busy,
  onStartFollowUp,
  onAddToProjectMemory,
  onRevealMarkdown,
  onOpenInMeReader,
  meReaderBusy,
  meReaderError,
  onRetryPortableSave,
}: {
  run: CollaborationRun;
  artifactId: string | null;
  busy: boolean;
  onStartFollowUp: (run: CollaborationRun) => void;
  onAddToProjectMemory: (run: CollaborationRun) => void;
  onRevealMarkdown: (run: CollaborationRun) => void;
  onOpenInMeReader: (run: CollaborationRun) => void;
  meReaderBusy: boolean;
  meReaderError: string | null;
  onRetryPortableSave: (
    run: CollaborationRun,
    repair: boolean,
  ) => Promise<void>;
}) {
  const [copied, setCopied] = useState(false);
  const artifact =
    (artifactId
      ? run.artifacts.find((candidate) => candidate.id === artifactId)
      : null) ??
    [...run.artifacts]
      .reverse()
      .find((candidate) => candidate.artifactKind === "final-synthesis") ??
    null;
  const source = artifact?.participantId
    ? run.participants.find(
        (participant) => participant.id === artifact.participantId,
      )
    : null;
  const isFinal = artifact?.artifactKind === "final-synthesis";

  async function copyAnalysis() {
    if (!artifact) return;
    await navigator.clipboard.writeText(artifact.content);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1_500);
  }

  return (
    <section
      className="collaboration-result-reader"
      aria-label="Discussion analysis"
    >
      <header>
        <div>
          <span className="workflow-eyebrow">
            <FileText size={13} aria-hidden="true" />
            {isFinal ? "Collaborative result" : "Participant analysis"}
          </span>
          <h3>{run.title || run.objective}</h3>
          <p>
            {source
              ? `${source.agentName} · ${source.executionTarget.providerId} / ${source.executionTarget.modelId ?? "Auto"}`
              : `${run.participants.length} participants · ${formatDate(run.completedAt ?? run.updatedAt)}`}
          </p>
        </div>
        <span className="ai-content-label">AI-generated content</span>
      </header>

      {artifact ? (
        <article className="collaboration-markdown">
          <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
              a: ({ href, children }) =>
                isWebUrl(href) ? (
                  <ExternalWebLink href={href}>{children}</ExternalWebLink>
                ) : (
                  <span title="Local file links open only through verified CNERD actions">
                    {children}
                  </span>
                ),
            }}
          >
            {artifact.content}
          </ReactMarkdown>
        </article>
      ) : (
        <div className="workflow-empty">
          <Clock3 size={22} />
          <h3>
            {run.state === "running"
              ? "Discussion in progress"
              : "No result available"}
          </h3>
          <p>
            Open Details to inspect participant progress, retries, and the
            operational timeline.
          </p>
        </div>
      )}

      {["sync-error", "conflict"].includes(run.portableState) && (
        <div className="collaboration-portable-error" role="alert">
          <AlertCircle size={16} aria-hidden="true" />
          <div>
            <strong>
              {run.portableState === "conflict"
                ? "Portable Markdown was changed outside CNERD"
                : "Result saved locally; portable copy needs attention"}
            </strong>
            <span>{run.portableError}</span>
          </div>
          <button
            className="button button-secondary"
            type="button"
            disabled={busy}
            onClick={() => void onRetryPortableSave(run, false)}
          >
            <RotateCcw size={13} /> Retry save
          </button>
          {run.portableState === "conflict" && (
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={() => void onRetryPortableSave(run, true)}
            >
              Preserve external & repair
            </button>
          )}
        </div>
      )}

      {meReaderError && (
        <p className="collaboration-mereader-error" role="alert">
          <AlertCircle size={14} aria-hidden="true" /> {meReaderError}
        </p>
      )}

      <footer className="collaboration-reader-actions">
        <div>
          <button
            className="button button-primary"
            type="button"
            disabled={!isFinal || busy}
            onClick={() => onStartFollowUp(run)}
          >
            <Play size={14} aria-hidden="true" /> Start follow-up discussion
          </button>
          <button
            className="button button-secondary"
            type="button"
            disabled={!isFinal || busy}
            onClick={() => onAddToProjectMemory(run)}
          >
            <Database size={14} aria-hidden="true" /> Add to project memory
          </button>
        </div>
        <div>
          <button
            className="button button-secondary"
            type="button"
            disabled={
              !isFinal ||
              !["ready", "disabled"].includes(run.portableState) ||
              busy ||
              meReaderBusy
            }
            onClick={() => onOpenInMeReader(run)}
            title={
              isFinal && !["ready", "disabled"].includes(run.portableState)
                ? "Finish saving the portable Markdown result first"
                : undefined
            }
          >
            {meReaderBusy ? (
              <LoaderCircle
                className="is-spinning"
                size={14}
                aria-hidden="true"
              />
            ) : (
              <BookOpen size={14} aria-hidden="true" />
            )}
            Open in meReader
          </button>
          <button
            className="button button-secondary"
            type="button"
            disabled={!artifact || run.portableState !== "ready" || busy}
            onClick={() => onRevealMarkdown(run)}
          >
            <FileText size={14} aria-hidden="true" /> Reveal Markdown
          </button>
          <button
            className="button button-secondary"
            type="button"
            disabled={!artifact || busy}
            onClick={() => void copyAnalysis()}
          >
            <Copy size={14} aria-hidden="true" /> {copied ? "Copied" : "Copy"}
          </button>
        </div>
      </footer>
    </section>
  );
}

function CollaborationDashboard({
  run,
  busy,
  machineReadOnly,
  onSelectFinalizer,
  onSelectWriter,
  onRetryParticipant,
  onOpenSession,
  onExport,
  onOpenInMeReader,
  meReaderBusy,
  meReaderError,
}: {
  run: CollaborationRun;
  busy: boolean;
  machineReadOnly: boolean;
  onSelectFinalizer: (runId: string, participantId: string) => Promise<void>;
  onSelectWriter: (runId: string, participantId: string) => Promise<void>;
  onRetryParticipant: (runId: string, participantId: string) => Promise<void>;
  onOpenSession: (sessionId: string) => void;
  onExport: (run: CollaborationRun) => Promise<void>;
  onOpenInMeReader: (run: CollaborationRun) => void;
  meReaderBusy: boolean;
  meReaderError: string | null;
}) {
  const [expandedArtifacts, setExpandedArtifacts] = useState<Set<string>>(() =>
    defaultExpandedArtifacts(run),
  );
  useEffect(() => {
    setExpandedArtifacts(defaultExpandedArtifacts(run));
  }, [run]);
  const retryableRun = [
    "failed",
    "paused",
    "waiting",
    "needs-attention",
  ].includes(run.state);
  const phases = collaborationPhases(run);
  const visibleEvents = run.timeline.filter((event) =>
    [
      "history-reconstructed",
      "run-started",
      "phase-started",
      "participant-dispatched",
      "artifact-saved",
      "handoff-delivered",
      "participant-completed",
      "participant-failed",
      "retry-started",
      "finalizer-selected",
      "synthesizer-started",
      "synthesis-resumed",
      "phase-completed",
      "run-needs-attention",
      "run-completed",
    ].includes(event.eventType),
  );
  const referencedArtifacts = new Set(
    visibleEvents
      .filter((event) => event.eventType === "artifact-saved")
      .map((event) => event.artifactId)
      .filter((id): id is string => Boolean(id)),
  );
  const unreferencedArtifacts = run.artifacts.filter(
    (artifact) => !referencedArtifacts.has(artifact.id),
  );
  const sharedInputs = collaborationSharedInputs(run);

  function setAllArtifacts(expanded: boolean) {
    setExpandedArtifacts(
      new Set(
        expanded
          ? run.artifacts.map((artifact) => artifact.id)
          : run.artifacts
              .filter((artifact) => artifact.artifactKind === "final-synthesis")
              .map((artifact) => artifact.id),
      ),
    );
  }

  function toggleArtifact(id: string, expanded: boolean) {
    setExpandedArtifacts((current) => {
      const next = new Set(current);
      if (expanded) next.add(id);
      else next.delete(id);
      return next;
    });
  }

  return (
    <section
      className="collaboration-dashboard"
      aria-label="Collaboration status"
    >
      <header>
        <div>
          <span className={`workflow-state is-${run.state}`}>
            {run.state === "needs-attention"
              ? "Needs attention"
              : capitalize(run.state)}
          </span>
          <h3>{run.objective}</h3>
          <p>{`${run.participants.length} participants · ${run.reviewRounds} peer round${run.reviewRounds === 1 ? "" : "s"} · Final synthesis is automatic`}</p>
        </div>
        <button
          className="button button-secondary"
          type="button"
          onClick={() => void onExport(run)}
          disabled={busy}
        >
          <Download size={14} /> Export Markdown
        </button>
      </header>

      {meReaderError && (
        <p className="collaboration-mereader-error" role="alert">
          <AlertCircle size={14} aria-hidden="true" /> {meReaderError}
        </p>
      )}

      <ol
        className="collaboration-phase-rail"
        aria-label="Collaboration phases"
      >
        {phases.map((phase, index) => (
          <li key={phase.id} className={`is-${phase.state}`}>
            <span>{index + 1}</span>
            <div>
              <strong>{phase.label}</strong>
              <small>{phase.status}</small>
            </div>
          </li>
        ))}
      </ol>

      {run.errorSummary && (
        <div className="collaboration-run-error" role="alert">
          <AlertCircle size={16} />
          <div>
            <strong>Collaboration needs attention</strong>
            <span>{run.errorSummary}</span>
          </div>
        </div>
      )}

      <div className="collaboration-lanes">
        {run.participants.map((participant) => (
          <article key={participant.id} className={`is-${participant.state}`}>
            <div>
              <span>Participant {participant.position + 1}</span>
              <strong>{participant.agentName}</strong>
            </div>
            {participant.id === run.finalizerParticipantId && (
              <span className="finalizer-badge">Final synthesizer</span>
            )}
            <p>
              {participant.executionTarget.providerId === "anthropic"
                ? "Claude"
                : "OpenAI"}{" "}
              · {participant.executionTarget.modelId ?? "Auto"}
            </p>
            <small>
              {participantPhaseLabel(run, participant)} ·{" "}
              {participantElapsed(run, participant)}
            </small>
            {participant.errorSummary && (
              <p className="collaboration-lane-error">
                {participant.errorSummary}
              </p>
            )}
            <div className="collaboration-lane-actions">
              {participant.sessionId && (
                <button
                  className="button button-secondary"
                  type="button"
                  onClick={() => onOpenSession(participant.sessionId!)}
                >
                  Open Session
                </button>
              )}
              {retryableRun &&
                (participant.state === "failed" ||
                  (run.state === "paused" &&
                    ["working", "queued", "interrupted"].includes(
                      participant.state,
                    ))) && (
                  <button
                    className="button button-secondary"
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void onRetryParticipant(run.id, participant.id)
                    }
                  >
                    <RotateCcw size={13} /> Retry failed phase
                  </button>
                )}
            </div>
          </article>
        ))}
      </div>
      <section
        className="collaboration-discussion"
        aria-labelledby="discussion-heading"
      >
        <header>
          <div>
            <span className="workflow-eyebrow">Ordered discussion</span>
            <h4 id="discussion-heading">Analysis, exchanges, and revisions</h4>
          </div>
          <div>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setAllArtifacts(true)}
            >
              Expand all
            </button>
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setAllArtifacts(false)}
            >
              Collapse earlier
            </button>
          </div>
        </header>
        {visibleEvents.length + unreferencedArtifacts.length === 0 ? (
          <div className="workflow-empty is-compact">
            <Clock3 size={18} />
            <p>Discussion events will appear as participants complete work.</p>
          </div>
        ) : (
          <ol className="collaboration-transcript">
            {visibleEvents.map((event) => {
              const artifact =
                event.eventType === "artifact-saved" && event.artifactId
                  ? run.artifacts.find(
                      (candidate) => candidate.id === event.artifactId,
                    )
                  : null;
              return (
                <li key={event.id} className={`is-${event.eventType}`}>
                  {artifact ? (
                    <CollaborationArtifact
                      run={run}
                      artifact={artifact}
                      expanded={
                        artifact.artifactKind === "final-synthesis" ||
                        expandedArtifacts.has(artifact.id)
                      }
                      onToggle={(open) => toggleArtifact(artifact.id, open)}
                      onOpenInMeReader={onOpenInMeReader}
                      busy={busy || meReaderBusy}
                    />
                  ) : (
                    <div className="collaboration-event-row">
                      {event.eventType === "handoff-delivered" ? (
                        <Route size={15} />
                      ) : event.eventType.includes("failed") ||
                        event.eventType === "run-needs-attention" ? (
                        <AlertCircle size={15} />
                      ) : event.eventType.includes("started") ||
                        event.eventType.includes("dispatched") ? (
                        <LoaderCircle
                          className={
                            run.state === "running" ? "is-spinning" : undefined
                          }
                          size={15}
                        />
                      ) : (
                        <Check size={15} />
                      )}
                      <span>{event.summary}</span>
                      <time dateTime={event.createdAt}>
                        {formatDate(event.createdAt)}
                      </time>
                    </div>
                  )}
                </li>
              );
            })}
            {unreferencedArtifacts.map((artifact) => (
              <li key={artifact.id} className="is-artifact-saved">
                <CollaborationArtifact
                  run={run}
                  artifact={artifact}
                  expanded={
                    artifact.artifactKind === "final-synthesis" ||
                    expandedArtifacts.has(artifact.id)
                  }
                  onToggle={(open) => toggleArtifact(artifact.id, open)}
                  onOpenInMeReader={onOpenInMeReader}
                  busy={busy || meReaderBusy}
                />
              </li>
            ))}
          </ol>
        )}
      </section>

      {(run.currentPhase === "awaiting-finalizer" ||
        run.currentPhase === "synthesis-needs-attention") && (
        <div className="finalizer-picker">
          <div>
            <strong>
              {run.currentPhase === "synthesis-needs-attention"
                ? "Retry or choose another final synthesizer"
                : "Choose who creates the final synthesis"}
            </strong>
            <span>
              The selected participant receives every original input and peer
              artifact, then writes a new result. Selection is never changed
              silently.
            </span>
          </div>
          <div>
            {run.participants
              .filter((participant) => participant.state !== "failed")
              .map((participant) => (
                <button
                  key={participant.id}
                  className="button button-primary"
                  type="button"
                  disabled={busy}
                  onClick={() => void onSelectFinalizer(run.id, participant.id)}
                >
                  {participant.agentName} ·{" "}
                  {participant.executionTarget.providerId === "anthropic"
                    ? "Claude"
                    : "OpenAI"}
                </button>
              ))}
          </div>
        </div>
      )}
      {run.currentPhase === "awaiting-writer" && (
        <div className="finalizer-picker writer-picker">
          <div>
            <strong>Select the sole writing participant</strong>
            <span>
              {machineReadOnly
                ? "Writing is unavailable because the machine permission ceiling is read-only."
                : "This is always a manual decision, even in YOLO mode. All other lanes remain read-only; verification runs afterward."}
            </span>
          </div>
          <div>
            {run.participants
              .filter(
                (participant) =>
                  participant.state !== "failed" &&
                  participant.executionTarget.providerId === "codex",
              )
              .map((participant) => (
                <button
                  key={participant.id}
                  className="button button-primary"
                  type="button"
                  disabled={busy || machineReadOnly}
                  onClick={() => void onSelectWriter(run.id, participant.id)}
                >
                  Apply with {participant.agentName}
                </button>
              ))}
          </div>
        </div>
      )}
      <details className="collaboration-technical-details">
        <summary>Technical details</summary>
        <dl>
          <div>
            <dt>Shared inputs</dt>
            <dd>
              {sharedInputs.length > 0
                ? sharedInputs.join(", ")
                : "No pinned shared inputs"}
            </dd>
          </div>
          <div>
            <dt>Approval policy</dt>
            <dd>{run.approvalPolicy === "yolo" ? "YOLO" : "Manual"}</dd>
          </div>
        </dl>
        <pre>{run.inputSnapshotJson}</pre>
        <pre>{run.contextSnapshotJson}</pre>
      </details>
    </section>
  );
}

function CollaborationArtifact({
  run,
  artifact,
  expanded,
  onToggle,
  onOpenInMeReader,
  busy,
}: {
  run: CollaborationRun;
  artifact: CollaborationRun["artifacts"][number];
  expanded: boolean;
  onToggle: (expanded: boolean) => void;
  onOpenInMeReader: (run: CollaborationRun) => void;
  busy: boolean;
}) {
  const source = run.participants.find(
    (participant) => participant.id === artifact.participantId,
  );
  const final = artifact.artifactKind === "final-synthesis";
  if (final) {
    return (
      <article className="collaboration-artifact is-final">
        <header className="collaboration-artifact-header">
          <span>
            <strong>{source?.agentName ?? "Workflow"}</strong>
            <small>
              {artifactLabel(artifact.artifactKind, artifact.round)} ·{" "}
              {source
                ? `${source.executionTarget.providerId === "anthropic" ? "Claude" : "OpenAI"} / ${source.executionTarget.modelId ?? "Auto"}`
                : "System"}
            </small>
          </span>
          <span className="collaboration-artifact-actions">
            <span className="finalizer-badge">Final team answer</span>
            <button
              className="button button-secondary"
              type="button"
              disabled={
                !["ready", "disabled"].includes(run.portableState) || busy
              }
              onClick={() => onOpenInMeReader(run)}
              title={
                !["ready", "disabled"].includes(run.portableState)
                  ? "Finish saving the portable Markdown result first"
                  : undefined
              }
            >
              {busy ? (
                <LoaderCircle
                  className="is-spinning"
                  size={13}
                  aria-hidden="true"
                />
              ) : (
                <BookOpen size={13} aria-hidden="true" />
              )}
              Open in meReader
            </button>
          </span>
        </header>
        <div className="collaboration-artifact-markdown">
          <ReactMarkdown
            remarkPlugins={[remarkGfm]}
            components={{
              a: ({ href, children }) =>
                isWebUrl(href) ? (
                  <ExternalWebLink href={href}>{children}</ExternalWebLink>
                ) : (
                  <span title="Local file links open only through verified CNERD actions">
                    {children}
                  </span>
                ),
            }}
          >
            {artifact.content}
          </ReactMarkdown>
        </div>
      </article>
    );
  }
  return (
    <details
      className="collaboration-artifact"
      open={expanded}
      onToggle={(event) => onToggle(event.currentTarget.open)}
    >
      <summary>
        <span>
          <strong>{source?.agentName ?? "Workflow"}</strong>
          <small>
            {artifactLabel(artifact.artifactKind, artifact.round)} ·{" "}
            {source
              ? `${source.executionTarget.providerId === "anthropic" ? "Claude" : "OpenAI"} / ${source.executionTarget.modelId ?? "Auto"}`
              : "System"}
          </small>
        </span>
      </summary>
      <pre>{artifact.content}</pre>
    </details>
  );
}

function defaultExpandedArtifacts(run: CollaborationRun): Set<string> {
  const ids = new Set<string>();
  for (const participant of run.participants) {
    const participantArtifacts = run.artifacts.filter(
      (artifact) => artifact.participantId === participant.id,
    );
    const latest = participantArtifacts[participantArtifacts.length - 1];
    if (latest) ids.add(latest.id);
  }
  for (const artifact of run.artifacts) {
    if (artifact.artifactKind === "final-synthesis") ids.add(artifact.id);
  }
  return ids;
}

function collaborationPhases(run: CollaborationRun) {
  const phases = [
    {
      id: "independent",
      label: "Independent",
      complete: run.participants.every((participant) =>
        run.artifacts.some(
          (artifact) =>
            artifact.participantId === participant.id &&
            artifact.artifactKind === "initial",
        ),
      ),
    },
    ...Array.from({ length: run.reviewRounds }, (_, index) => ({
      id: `peer-round-${index + 1}`,
      label: `Peer round ${index + 1}`,
      complete: run.participants.every((participant) =>
        run.artifacts.some(
          (artifact) =>
            artifact.participantId === participant.id &&
            artifact.artifactKind === "revision" &&
            artifact.round === index + 1,
        ),
      ),
    })),
    {
      id: "synthesis",
      label: "Final synthesis",
      complete: run.artifacts.some(
        (artifact) => artifact.artifactKind === "final-synthesis",
      ),
    },
  ];
  return phases.map((phase) => {
    const active =
      !phase.complete &&
      (run.currentPhase.includes(phase.id) ||
        (phase.id === "independent" && run.currentPhase.includes("initial")) ||
        (phase.id === "synthesis" && run.currentPhase.includes("synthesis")));
    return {
      ...phase,
      state: phase.complete ? "completed" : active ? "active" : "pending",
      status: phase.complete ? "Complete" : active ? "Working" : "Waiting",
    };
  });
}

function participantPhaseLabel(
  run: CollaborationRun,
  participant: CollaborationRun["participants"][number],
): string {
  if (participant.state === "failed") return "Failed — retry available";
  if (participant.state === "working") {
    if (run.currentPhase === "synthesis") return "Writing final synthesis";
    const round = run.currentPhase.match(/peer-round-(\d+)/)?.[1];
    return round
      ? `Reviewing round ${round} of ${run.reviewRounds}`
      : "Writing independent analysis";
  }
  const hasInitial = run.artifacts.some(
    (artifact) =>
      artifact.participantId === participant.id &&
      artifact.artifactKind === "initial",
  );
  if (!hasInitial) return "Waiting for independent analysis";
  if (participant.completedRounds >= run.reviewRounds) {
    return participant.id === run.finalizerParticipantId &&
      run.state === "completed"
      ? "Final synthesis complete"
      : "Peer review complete";
  }
  return `Independent analysis complete — peer round ${participant.completedRounds + 1} next`;
}

function artifactLabel(kind: string, round: number): string {
  if (kind === "initial") return "Independent analysis";
  if (kind === "revision") return `Peer-review revision ${round}`;
  if (kind === "final-synthesis") return "Final synthesis";
  return capitalize(kind.replace(/-/g, " "));
}

function collaborationSharedInputs(run: CollaborationRun): string[] {
  try {
    const inputs: unknown = JSON.parse(run.inputSnapshotJson);
    if (!Array.isArray(inputs)) return [];
    return inputs
      .map((input) => {
        if (!input || typeof input !== "object") return null;
        const value = input as { name?: unknown; path?: unknown };
        if (typeof value.name === "string") return value.name;
        if (typeof value.path !== "string") return null;
        return value.path.split(/[\\/]/).filter(Boolean).pop() ?? value.path;
      })
      .filter((name): name is string => Boolean(name));
  } catch {
    return [];
  }
}

function participantElapsed(
  run: CollaborationRun,
  participant: CollaborationRun["participants"][number],
): string {
  if (!participant.startedAt) return "Not started";
  const start = Date.parse(participant.startedAt);
  const end = participant.completedAt
    ? Date.parse(participant.completedAt)
    : run.state === "running"
      ? Date.now()
      : Date.parse(run.updatedAt);
  if (!Number.isFinite(start) || !Number.isFinite(end)) return "Timing unknown";
  const seconds = Math.max(0, Math.floor((end - start) / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  const remainder = seconds % 60;
  return `${minutes}m ${remainder}s`;
}

interface WorkflowStageProps {
  step: WorkflowStep;
  retryLimit: number;
  busy: boolean;
  runtimeBusy: boolean;
  writerBlocked: boolean;
  nextStepName: string | null;
  handoff: string;
  onHandoffChange: (value: string) => void;
  onStart: () => void;
  onApprove: () => void;
  onRetry: () => void;
}

function WorkflowStage({
  step,
  retryLimit,
  busy,
  runtimeBusy,
  writerBlocked,
  nextStepName,
  handoff,
  onHandoffChange,
  onStart,
  onApprove,
  onRetry,
}: WorkflowStageProps) {
  const stateLabel = STEP_STATE_LABELS[step.state] ?? capitalize(step.state);
  const finalStage = step.position === 3;
  const StateIcon =
    step.state === "completed"
      ? CheckCircle2
      : step.state === "running"
        ? LoaderCircle
        : step.state === "awaiting_checkpoint"
          ? Clock3
          : step.state === "failed"
            ? AlertCircle
            : Circle;

  return (
    <li className={`workflow-stage is-${step.state}`}>
      <div className="workflow-stage-marker" aria-hidden="true">
        <StateIcon
          className={step.state === "running" ? "is-spinning" : undefined}
          size={17}
        />
      </div>
      <div className="workflow-stage-content">
        <div className="workflow-stage-heading">
          <div>
            <span>Stage {step.position + 1}</span>
            <h4>{step.name}</h4>
          </div>
          <span className={`workflow-step-state is-${step.state}`}>
            {stateLabel}
          </span>
        </div>
        <p>{step.instructions}</p>
        <div className="workflow-stage-meta">
          <span>
            Attempt {step.retryCount + 1} of {retryLimit + 1}
          </span>
          {step.attempts.length > 0 && (
            <span>
              {step.attempts.length} recorded run
              {step.attempts.length === 1 ? "" : "s"}
            </span>
          )}
        </div>

        {step.state === "ready" && (
          <div className="workflow-stage-action">
            <span>
              {writerBlocked
                ? "This stage needs workspace-write access. Raise the machine ceiling before starting it."
                : `Starts a new ${step.name} session with this stage only.`}
            </span>
            <button
              className="button button-primary"
              type="button"
              onClick={onStart}
              disabled={busy || runtimeBusy || writerBlocked}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Play size={14} fill="currentColor" />
              )}
              Start {step.name}
            </button>
          </div>
        )}

        {step.state === "running" && (
          <div className="workflow-stage-notice is-running">
            <LoaderCircle className="is-spinning" size={14} />
            {step.autoContinue && nextStepName
              ? `This stage is running in the main workspace. When it finishes successfully, CNERD will preserve its handoff, close this idle session, and start ${nextStepName}.`
              : "This stage is running in the main workspace. It cannot advance until the run finishes and you approve its handoff."}
          </div>
        )}

        {step.state === "awaiting_checkpoint" && (
          <div className="workflow-checkpoint">
            <label>
              <span>
                {finalStage
                  ? "Final release checkpoint note"
                  : "Approved handoff to the next stage"}
              </span>
              <textarea
                value={handoff}
                onChange={(event) => onHandoffChange(event.currentTarget.value)}
                maxLength={2000}
                rows={3}
                placeholder={
                  finalStage
                    ? "Summarize the final evidence and release-readiness decision."
                    : "Summarize only the decisions and evidence the next stage needs."
                }
                disabled={busy}
              />
              <small>{handoff.length}/2,000</small>
            </label>
            <button
              className="button button-primary"
              type="button"
              onClick={onApprove}
              disabled={busy || handoff.trim().length < 3}
            >
              {busy ? (
                <LoaderCircle className="is-spinning" size={14} />
              ) : (
                <Check size={14} />
              )}
              {finalStage ? "Complete workflow" : "Approve checkpoint"}
            </button>
          </div>
        )}

        {step.state === "failed" && (
          <div className="workflow-stage-action is-failed">
            <span>
              {step.retryCount < retryLimit
                ? `${retryLimit - step.retryCount} retries remain.`
                : "The retry budget is exhausted. Cancel this workflow to stop."}
            </span>
            {step.retryCount < retryLimit && (
              <button
                className="button button-secondary"
                type="button"
                onClick={onRetry}
                disabled={busy || runtimeBusy}
              >
                <RotateCcw size={14} /> Prepare retry
              </button>
            )}
          </div>
        )}

        {step.handoffNote && (
          <details className="workflow-handoff-record">
            <summary>Approved handoff</summary>
            <p>{step.handoffNote}</p>
          </details>
        )}
      </div>
    </li>
  );
}

function capitalize(value: string) {
  return `${value.charAt(0).toUpperCase()}${value.slice(1)}`;
}

function workflowStateLabel(value: string) {
  return value === "ended" ? "Cancelled" : capitalize(value);
}

function formatDate(value: string) {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  }).format(new Date(value));
}

function truncate(value: string, limit: number) {
  return value.length > limit ? `${value.slice(0, limit - 1)}…` : value;
}

function messageFromError(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
