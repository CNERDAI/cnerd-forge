import { FormEvent, useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  ArrowLeft,
  CalendarClock,
  CheckCircle2,
  CircleSlash2,
  Clock3,
  GitBranch,
  ListChecks,
  LoaderCircle,
  Pause,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Send,
  SkipForward,
  Workflow,
} from "lucide-react";
import type {
  CollaborationRun,
  DeliveryWorkflow,
  Environment,
  ScheduledWorkflow,
  ScheduledWorkflowRun,
  ScheduleTriggerKind,
} from "../modules/core/types";
import {
  defaultLocalDateTimeParts,
  localDateTime,
  type DayPeriod,
} from "../modules/scheduler/local-time";

export interface ScheduleCreateInput {
  environmentId?: string;
  name: string;
  objective: string;
  retryLimit: number;
  approvalPolicy: "manual" | "yolo";
  triggerKind: ScheduleTriggerKind;
  scheduledAt?: string;
  intervalMinutes?: number;
  dependsOnScheduleId?: string;
}

interface SchedulerDialogProps {
  projectName: string;
  isGitProject: boolean;
  schedules: ScheduledWorkflow[];
  environments?: Environment[];
  activeWorkflow: DeliveryWorkflow | null;
  collaborationRuns?: CollaborationRun[];
  busy: boolean;
  refreshing: boolean;
  readOnly?: boolean;
  error: string | null;
  onClose: () => void;
  onCreate: (input: ScheduleCreateInput) => Promise<boolean>;
  onSetState: (
    schedule: ScheduledWorkflow,
    state: "active" | "paused",
  ) => Promise<void>;
  onRunNow: (schedule: ScheduledWorkflow) => Promise<void>;
  onDispatch: (
    schedule: ScheduledWorkflow,
    run: ScheduledWorkflowRun,
  ) => Promise<void>;
  onSkip: (run: ScheduledWorkflowRun) => Promise<void>;
  onRefresh: () => Promise<void>;
}

type SchedulerView = "queue" | "new" | string;

const TRIGGER_LABELS: Record<string, string> = {
  once: "One time",
  interval: "Recurring interval",
  workflow_completed: "After a workflow completes",
  git_dirty: "When Git changes appear",
};

const RUN_STATE_LABELS: Record<string, string> = {
  pending: "Pending approval",
  dispatched: "Workflow active",
  completed: "Completed",
  ended: "Workflow cancelled",
  skipped: "Skipped",
};

const HOUR_OPTIONS = Array.from({ length: 12 }, (_, index) =>
  String(index + 1).padStart(2, "0"),
);
const MINUTE_OPTIONS = Array.from({ length: 60 }, (_, index) =>
  String(index).padStart(2, "0"),
);

export function SchedulerDialog({
  projectName,
  isGitProject,
  schedules,
  environments = [],
  activeWorkflow,
  collaborationRuns = [],
  busy,
  refreshing,
  readOnly = false,
  error,
  onClose,
  onCreate,
  onSetState,
  onRunNow,
  onDispatch,
  onSkip,
  onRefresh,
}: SchedulerDialogProps) {
  const [view, setView] = useState<SchedulerView>(
    schedules.length > 0 || readOnly ? "queue" : "new",
  );

  useEffect(() => {
    if (view === "new" || view === "queue") return;
    if (!schedules.some((schedule) => schedule.id === view)) setView("queue");
  }, [schedules, view]);

  useEffect(() => {
    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape" && !busy) onClose();
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [busy, onClose]);

  const allRuns = useMemo(
    () =>
      schedules
        .flatMap((schedule) => schedule.runs.map((run) => ({ schedule, run })))
        .sort(
          (left, right) =>
            new Date(right.run.queuedAt).getTime() -
            new Date(left.run.queuedAt).getTime(),
        ),
    [schedules],
  );
  const pending = allRuns.filter(({ run }) => run.state === "pending");
  const selectedSchedule = schedules.find((schedule) => schedule.id === view);

  return (
    <div className="scheduler-workspace">
      <section
        className="scheduler-dialog"
        role="main"
        aria-labelledby="scheduler-dialog-title"
      >
        <header className="decision-dialog-header scheduler-dialog-header">
          <div className="workflow-screen-heading">
            {!readOnly && (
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
            )}
            <div>
              <span className="workflow-eyebrow">
                <CalendarClock size={13} /> Local scheduler
              </span>
              <h2 id="scheduler-dialog-title">Scheduled workflows</h2>
              <p>
                Observe {projectName} and queue bounded workflow requests.
                Manual runs wait for approval; YOLO runs start automatically
                when runtime gates permit.
              </p>
            </div>
          </div>
          <div className="scheduler-header-actions">
            <button
              className="icon-button"
              type="button"
              onClick={() => void onRefresh()}
              disabled={busy || refreshing}
              aria-label="Evaluate schedules now"
              title="Evaluate schedules now"
            >
              <RefreshCw
                className={refreshing ? "is-spinning" : undefined}
                size={16}
              />
            </button>
          </div>
        </header>

        {error && (
          <p className="workflow-error" role="alert">
            <AlertCircle size={14} /> {error}
          </p>
        )}

        {collaborationRuns.some(
          (run) => !["completed", "cancelled"].includes(run.state),
        ) && (
          <section
            className="scheduler-active-collaborations"
            aria-label="Active collaborations"
          >
            <header>
              <Workflow size={14} />
              <strong>Active workflows</strong>
            </header>
            {collaborationRuns
              .filter((run) => !["completed", "cancelled"].includes(run.state))
              .map((run) => (
                <article key={run.id}>
                  <div>
                    <strong>{run.objective}</strong>
                    <span>
                      {capitalize(run.currentPhase.replace(/-/g, " "))}
                    </span>
                  </div>
                  <small>
                    {
                      run.participants.filter(
                        (participant) => participant.state === "ready",
                      ).length
                    }
                    /{run.participants.length} ready · {run.approvalPolicy}
                  </small>
                </article>
              ))}
          </section>
        )}

        <div className="scheduler-dialog-body">
          <nav className="scheduler-nav" aria-label="Scheduler sections">
            <button
              type="button"
              className={`scheduler-nav-item${view === "queue" ? " is-active" : ""}`}
              onClick={() => setView("queue")}
            >
              <span className="scheduler-nav-icon">
                <ListChecks size={15} />
              </span>
              <span>
                <strong>Queue</strong>
                <small>
                  {pending.length > 0
                    ? `${pending.length} awaiting approval`
                    : "No pending requests"}
                </small>
              </span>
              {pending.length > 0 && (
                <span className="scheduler-count">{pending.length}</span>
              )}
            </button>

            <button
              type="button"
              className={`scheduler-nav-item scheduler-new-item${view === "new" ? " is-active" : ""}`}
              onClick={() => setView("new")}
            >
              <span className="scheduler-nav-icon">
                <Plus size={15} />
              </span>
              <span>
                <strong>New schedule</strong>
                <small>Add a bounded local trigger</small>
              </span>
            </button>

            <div className="scheduler-nav-heading">
              <span>Schedules</span>
              <span>{schedules.length}</span>
            </div>
            {schedules.length > 0 ? (
              schedules.map((schedule) => (
                <button
                  key={schedule.id}
                  type="button"
                  className={`scheduler-nav-item${view === schedule.id ? " is-active" : ""}`}
                  onClick={() => setView(schedule.id)}
                >
                  <span className="scheduler-nav-icon">
                    <TriggerIcon trigger={schedule.triggerKind} />
                  </span>
                  <span>
                    <strong>{schedule.name}</strong>
                    <small>{scheduleSummary(schedule)}</small>
                  </span>
                  <span
                    className={`schedule-status-dot is-${schedule.state}`}
                    aria-label={capitalize(schedule.state)}
                    title={capitalize(schedule.state)}
                  />
                </button>
              ))
            ) : (
              <p className="scheduler-nav-empty">No schedules yet.</p>
            )}
          </nav>

          <section className="scheduler-content">
            {view === "queue" && (
              <QueueView
                pending={pending}
                history={allRuns.filter(({ run }) => run.state !== "pending")}
                activeWorkflow={activeWorkflow}
                busy={busy}
                onDispatch={onDispatch}
                onSkip={onSkip}
                onCreate={() => setView("new")}
                readOnly={readOnly}
              />
            )}
            {view === "new" && !readOnly && (
              <ScheduleForm
                schedules={schedules}
                environments={environments}
                isGitProject={isGitProject}
                busy={busy}
                onCreate={async (input) => {
                  const created = await onCreate(input);
                  if (created) setView("queue");
                  return created;
                }}
              />
            )}
            {selectedSchedule && (
              <ScheduleDetail
                schedule={selectedSchedule}
                schedules={schedules}
                busy={busy}
                onSetState={onSetState}
                onRunNow={onRunNow}
              />
            )}
          </section>
        </div>
      </section>
    </div>
  );
}

interface QueueViewProps {
  pending: Array<{
    schedule: ScheduledWorkflow;
    run: ScheduledWorkflowRun;
  }>;
  history: Array<{
    schedule: ScheduledWorkflow;
    run: ScheduledWorkflowRun;
  }>;
  activeWorkflow: DeliveryWorkflow | null;
  busy: boolean;
  onDispatch: (
    schedule: ScheduledWorkflow,
    run: ScheduledWorkflowRun,
  ) => Promise<void>;
  onSkip: (run: ScheduledWorkflowRun) => Promise<void>;
  onCreate: () => void;
  readOnly?: boolean;
}

function QueueView({
  pending,
  history,
  activeWorkflow,
  busy,
  onDispatch,
  onSkip,
  onCreate,
  readOnly = false,
}: QueueViewProps) {
  return (
    <section className="scheduler-view" aria-labelledby="scheduler-queue-title">
      <div className="scheduler-view-heading">
        <div>
          <span className="workflow-eyebrow">Approval boundary</span>
          <h3 id="scheduler-queue-title">Workflow queue</h3>
          <p>
            A trigger can add a request here. Manual requests wait for you; YOLO
            requests dispatch automatically when safe.
          </p>
        </div>
        <span className="scheduler-view-count">{pending.length} pending</span>
      </div>

      {activeWorkflow && pending.length > 0 && (
        <div className="scheduler-blocked-notice">
          <Clock3 size={15} />
          Finish or end the current workflow before dispatching another queue
          item. Pending requests are preserved.
        </div>
      )}

      {pending.length > 0 ? (
        <ul className="scheduler-run-list">
          {pending.map(({ schedule, run }) => {
            const dependencyBlocked = !schedule.dependencySatisfied;
            return (
              <li key={run.id} className="scheduler-run-row is-pending">
                <div className="scheduler-run-copy">
                  <span>
                    {TRIGGER_LABELS[run.triggerKind] ?? run.triggerKind} ·{" "}
                    {formatDate(run.queuedAt)}
                  </span>
                  <h4>{schedule.name}</h4>
                  <p>{schedule.objective}</p>
                  {dependencyBlocked && (
                    <small>Waiting for the prerequisite schedule.</small>
                  )}
                </div>
                <div className="scheduler-run-actions">
                  <button
                    className="button button-secondary"
                    type="button"
                    onClick={() => void onSkip(run)}
                    disabled={busy}
                  >
                    <SkipForward size={14} /> Skip
                  </button>
                  <button
                    className="button button-primary"
                    type="button"
                    onClick={() => void onDispatch(schedule, run)}
                    disabled={
                      readOnly ||
                      busy ||
                      !!activeWorkflow ||
                      !schedule.dependencySatisfied
                    }
                  >
                    {busy ? (
                      <LoaderCircle className="is-spinning" size={14} />
                    ) : (
                      <Send size={14} />
                    )}
                    Create workflow
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      ) : (
        <div className="scheduler-empty">
          <ListChecks size={22} />
          <h4>The queue is clear</h4>
          <p>
            Due triggers will appear here without starting an agent or spending
            tokens.
          </p>
          {!readOnly && (
            <button
              className="button button-secondary"
              type="button"
              onClick={onCreate}
            >
              <Plus size={14} /> New schedule
            </button>
          )}
        </div>
      )}

      {history.length > 0 && (
        <section className="scheduler-history">
          <div className="scheduler-section-heading">
            <h4>Recent history</h4>
            <span>{history.length}</span>
          </div>
          <ul className="scheduler-history-list">
            {history.slice(0, 20).map(({ schedule, run }) => (
              <RunHistoryRow key={run.id} schedule={schedule} run={run} />
            ))}
          </ul>
        </section>
      )}
    </section>
  );
}

interface ScheduleFormProps {
  schedules: ScheduledWorkflow[];
  environments: Environment[];
  isGitProject: boolean;
  busy: boolean;
  onCreate: (input: ScheduleCreateInput) => Promise<boolean>;
}

function ScheduleForm({
  schedules,
  environments,
  isGitProject,
  busy,
  onCreate,
}: ScheduleFormProps) {
  const [name, setName] = useState("");
  const [objective, setObjective] = useState("");
  const [triggerKind, setTriggerKind] = useState<ScheduleTriggerKind>("once");
  const defaultScheduleTime = useMemo(() => defaultLocalDateTimeParts(), []);
  const earliestScheduleDate = useMemo(
    () => defaultLocalDateTimeParts(0).date,
    [],
  );
  const [scheduledDate, setScheduledDate] = useState(defaultScheduleTime.date);
  const [scheduledHour, setScheduledHour] = useState(defaultScheduleTime.hour);
  const [scheduledMinute, setScheduledMinute] = useState(
    defaultScheduleTime.minute,
  );
  const [scheduledPeriod, setScheduledPeriod] = useState<DayPeriod>(
    defaultScheduleTime.period,
  );
  const [intervalAmount, setIntervalAmount] = useState(1);
  const [intervalUnit, setIntervalUnit] = useState<
    "minutes" | "hours" | "days"
  >("hours");
  const [retryLimit, setRetryLimit] = useState(1);
  const [yolo, setYolo] = useState(false);
  const [dependencyId, setDependencyId] = useState("");
  const [environmentId, setEnvironmentId] = useState(
    () =>
      environments.find(
        (environment) =>
          environment.kind === "primary" && environment.state === "ready",
      )?.id ??
      environments.find((environment) => environment.state === "ready")?.id ??
      "",
  );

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

  const intervalMinutes =
    intervalAmount *
    (intervalUnit === "days" ? 1440 : intervalUnit === "hours" ? 60 : 1);
  const intervalValid = intervalMinutes >= 15 && intervalMinutes <= 10080;
  const selectedScheduleTime = localDateTime({
    date: scheduledDate,
    hour: scheduledHour,
    minute: scheduledMinute,
    period: scheduledPeriod,
  });
  const timeZone =
    Intl.DateTimeFormat().resolvedOptions().timeZone || "Local time zone";
  const schedulePreview = selectedScheduleTime
    ? new Intl.DateTimeFormat(undefined, {
        weekday: "long",
        month: "long",
        day: "numeric",
        year: "numeric",
        hour: "numeric",
        minute: "2-digit",
        timeZoneName: "short",
      }).format(selectedScheduleTime)
    : null;
  const scheduleTimeIsPast =
    triggerKind === "once" &&
    (!selectedScheduleTime || selectedScheduleTime.getTime() <= Date.now());

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    if (triggerKind === "once" && !selectedScheduleTime) return;
    const created = await onCreate({
      environmentId: environmentId || undefined,
      name,
      objective,
      retryLimit,
      approvalPolicy: yolo ? "yolo" : "manual",
      triggerKind,
      scheduledAt:
        triggerKind === "once"
          ? selectedScheduleTime?.toISOString()
          : undefined,
      intervalMinutes: triggerKind === "interval" ? intervalMinutes : undefined,
      dependsOnScheduleId: dependencyId || undefined,
    });
    if (created) {
      setName("");
      setObjective("");
    }
  }

  const formValid =
    name.trim().length >= 3 &&
    objective.trim().length >= 3 &&
    (triggerKind !== "once" ||
      (selectedScheduleTime !== null &&
        selectedScheduleTime.getTime() > Date.now())) &&
    (triggerKind !== "interval" || intervalValid);

  return (
    <form
      className="scheduler-form"
      onSubmit={(event) => void handleSubmit(event)}
    >
      <div className="scheduler-view-heading">
        <div>
          <span className="workflow-eyebrow">New definition</span>
          <h3>Create a schedule</h3>
          <p>
            Choose one local trigger and the workflow request it should queue.
          </p>
        </div>
      </div>

      <div className="scheduler-form-grid">
        <section
          className="scheduler-form-section"
          aria-labelledby="scheduler-what-title"
        >
          <div className="scheduler-form-section-heading">
            <span aria-hidden="true">1</span>
            <div>
              <h4 id="scheduler-what-title">What and where</h4>
              <p>
                Describe the bounded workflow request and the checkout where it
                will run.
              </p>
            </div>
          </div>
          <div className="scheduler-section-fields">
            <label className="scheduler-field">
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
                    Primary checkout · resolved on dispatch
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
            <label className="scheduler-field">
              <span>Name</span>
              <input
                value={name}
                onChange={(event) => setName(event.currentTarget.value)}
                maxLength={80}
                placeholder="Example: Review after delivery"
                disabled={busy}
                autoFocus
              />
            </label>

            <label className="scheduler-field scheduler-field-wide">
              <span>Workflow objective</span>
              <textarea
                value={objective}
                onChange={(event) => setObjective(event.currentTarget.value)}
                maxLength={2000}
                rows={4}
                placeholder="Describe the outcome to queue. The scheduler will not send it to Codex."
                disabled={busy}
              />
              <small>{objective.length}/2,000</small>
            </label>
          </div>
        </section>

        <section
          className="scheduler-form-section"
          aria-labelledby="scheduler-when-title"
        >
          <div className="scheduler-form-section-heading">
            <span aria-hidden="true">2</span>
            <div>
              <h4 id="scheduler-when-title">When</h4>
              <p>
                Choose one trigger. Date and time are interpreted in your local
                time zone.
              </p>
            </div>
          </div>
          <div className="scheduler-section-fields">
            <label className="scheduler-field">
              <span>Trigger</span>
              <select
                value={triggerKind}
                onChange={(event) =>
                  setTriggerKind(
                    event.currentTarget.value as ScheduleTriggerKind,
                  )
                }
                disabled={busy}
              >
                <option value="once">One future time</option>
                <option value="interval">Recurring interval</option>
                <option value="workflow_completed">
                  After a workflow completes
                </option>
                {isGitProject && (
                  <option value="git_dirty">When Git changes appear</option>
                )}
              </select>
            </label>
            <label className="scheduler-yolo-option">
              <input
                type="checkbox"
                checked={yolo}
                onChange={(event) => setYolo(event.currentTarget.checked)}
                disabled={busy}
              />
              <span>
                <strong>YOLO mode</strong>
                <small>
                  Start the queued workflow automatically while CNERD is
                  running. Protected actions and writer selection still require
                  approval.
                </small>
              </span>
            </label>

            {triggerKind === "once" && (
              <div
                className="scheduler-field scheduler-date-time-field"
                role="group"
                aria-labelledby="scheduler-run-date-time-label"
              >
                <span id="scheduler-run-date-time-label">
                  Run date and time
                </span>
                <div className="scheduler-date-time-fields">
                  <input
                    type="date"
                    value={scheduledDate}
                    min={earliestScheduleDate}
                    onChange={(event) =>
                      setScheduledDate(event.currentTarget.value)
                    }
                    disabled={busy}
                    aria-label="Run date"
                  />
                  <div className="scheduler-time-fields">
                    <select
                      value={scheduledHour}
                      onChange={(event) =>
                        setScheduledHour(event.currentTarget.value)
                      }
                      disabled={busy}
                      aria-label="Run hour"
                    >
                      {HOUR_OPTIONS.map((hour) => (
                        <option key={hour} value={hour}>
                          {hour}
                        </option>
                      ))}
                    </select>
                    <span aria-hidden="true">:</span>
                    <select
                      value={scheduledMinute}
                      onChange={(event) =>
                        setScheduledMinute(event.currentTarget.value)
                      }
                      disabled={busy}
                      aria-label="Run minute"
                    >
                      {MINUTE_OPTIONS.map((minute) => (
                        <option key={minute} value={minute}>
                          {minute}
                        </option>
                      ))}
                    </select>
                    <select
                      value={scheduledPeriod}
                      onChange={(event) =>
                        setScheduledPeriod(
                          event.currentTarget.value as DayPeriod,
                        )
                      }
                      disabled={busy}
                      aria-label="Run time period"
                    >
                      <option value="AM">AM</option>
                      <option value="PM">PM</option>
                    </select>
                  </div>
                </div>
                <small className="scheduler-time-input-labels">
                  Date · Hour : Minute · AM/PM
                </small>
                <small className="scheduler-time-zone">
                  Local time · {timeZone}
                </small>
                {schedulePreview && (
                  <small className="scheduler-time-preview">
                    Scheduled for {schedulePreview}
                  </small>
                )}
                {scheduleTimeIsPast && (
                  <small className="scheduler-field-error" role="alert">
                    Choose a future date and time.
                  </small>
                )}
              </div>
            )}

            {triggerKind === "interval" && (
              <div className="scheduler-field">
                <span>Repeat every</span>
                <div className="scheduler-interval-fields">
                  <input
                    type="number"
                    min={1}
                    max={
                      intervalUnit === "minutes"
                        ? 10080
                        : intervalUnit === "hours"
                          ? 168
                          : 7
                    }
                    value={intervalAmount}
                    onChange={(event) =>
                      setIntervalAmount(Number(event.currentTarget.value))
                    }
                    disabled={busy}
                    aria-label="Interval amount"
                  />
                  <select
                    value={intervalUnit}
                    onChange={(event) =>
                      setIntervalUnit(
                        event.currentTarget.value as
                          "minutes" | "hours" | "days",
                      )
                    }
                    disabled={busy}
                    aria-label="Interval unit"
                  >
                    <option value="minutes">Minutes</option>
                    <option value="hours">Hours</option>
                    <option value="days">Days</option>
                  </select>
                </div>
                {!intervalValid && (
                  <small className="is-error">
                    Use 15 minutes to seven days.
                  </small>
                )}
              </div>
            )}
          </div>
        </section>

        <section
          className="scheduler-form-section"
          aria-labelledby="scheduler-safeguards-title"
        >
          <div className="scheduler-form-section-heading">
            <span aria-hidden="true">3</span>
            <div>
              <h4 id="scheduler-safeguards-title">Automation and safeguards</h4>
              <p>
                Set approval behavior, prerequisites, and bounded retry limits.
              </p>
            </div>
          </div>
          <div className="scheduler-section-fields">
            {(triggerKind === "workflow_completed" ||
              triggerKind === "git_dirty") && (
              <div className="scheduler-trigger-note">
                <TriggerIcon trigger={triggerKind} />
                {triggerKind === "workflow_completed"
                  ? "Queues once for each newly completed delivery workflow."
                  : "Queues on a clean-to-dirty Git edge and rearms after the project is clean."}
              </div>
            )}

            <label className="scheduler-field">
              <span>Prerequisite</span>
              <select
                value={dependencyId}
                onChange={(event) => setDependencyId(event.currentTarget.value)}
                disabled={busy}
              >
                <option value="">None</option>
                {schedules.map((schedule) => (
                  <option key={schedule.id} value={schedule.id}>
                    {schedule.name}
                  </option>
                ))}
              </select>
              <small>Waits for one completed scheduled workflow.</small>
            </label>

            <label className="scheduler-field">
              <span>Retries per workflow stage</span>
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
        </section>
      </div>

      <div className="scheduler-form-footer">
        <span>
          {yolo
            ? "Triggers auto-start bounded workflows locally; protected actions remain manual."
            : "Triggers queue requests locally. Dispatch and every workflow checkpoint stay manual."}
        </span>
        <button
          className="button button-primary"
          type="submit"
          disabled={busy || !formValid}
        >
          {busy ? (
            <LoaderCircle className="is-spinning" size={14} />
          ) : (
            <CalendarClock size={14} />
          )}
          Create schedule
        </button>
      </div>
    </form>
  );
}

interface ScheduleDetailProps {
  schedule: ScheduledWorkflow;
  schedules: ScheduledWorkflow[];
  busy: boolean;
  onSetState: (
    schedule: ScheduledWorkflow,
    state: "active" | "paused",
  ) => Promise<void>;
  onRunNow: (schedule: ScheduledWorkflow) => Promise<void>;
}

function ScheduleDetail({
  schedule,
  schedules,
  busy,
  onSetState,
  onRunNow,
}: ScheduleDetailProps) {
  const dependency = schedules.find(
    (candidate) => candidate.id === schedule.dependsOnScheduleId,
  );
  return (
    <section className="scheduler-view" aria-labelledby="schedule-detail-title">
      <div className="scheduler-detail-heading">
        <div>
          <span className="workflow-eyebrow">
            <TriggerIcon trigger={schedule.triggerKind} />
            {TRIGGER_LABELS[schedule.triggerKind] ?? schedule.triggerKind}
          </span>
          <h3 id="schedule-detail-title">{schedule.name}</h3>
          <p>{schedule.objective}</p>
        </div>
        <span className={`schedule-state is-${schedule.state}`}>
          {capitalize(schedule.state)}
        </span>
      </div>

      {schedule.lastError && (
        <div className="scheduler-blocked-notice is-error">
          <AlertCircle size={15} /> {schedule.lastError}
        </div>
      )}
      {dependency && !schedule.dependencySatisfied && (
        <div className="scheduler-blocked-notice">
          <Clock3 size={15} /> Waiting for “{dependency.name}” to complete a
          scheduled workflow.
        </div>
      )}

      <dl className="scheduler-details">
        <div>
          <dt>Next trigger</dt>
          <dd>{nextTriggerLabel(schedule)}</dd>
        </div>
        <div>
          <dt>Retries</dt>
          <dd>{schedule.retryLimit} per workflow stage</dd>
        </div>
        <div>
          <dt>Approval</dt>
          <dd>{schedule.approvalPolicy === "yolo" ? "YOLO" : "Manual"}</dd>
        </div>
        <div>
          <dt>Last checked</dt>
          <dd>
            {schedule.lastEvaluatedAt
              ? formatDate(schedule.lastEvaluatedAt)
              : "Not checked yet"}
          </dd>
        </div>
        <div>
          <dt>Prerequisite</dt>
          <dd>{dependency?.name ?? "None"}</dd>
        </div>
      </dl>

      {schedule.state !== "completed" && (
        <div className="scheduler-detail-actions">
          <button
            className="button button-secondary"
            type="button"
            onClick={() =>
              void onSetState(
                schedule,
                schedule.state === "paused" ? "active" : "paused",
              )
            }
            disabled={busy}
          >
            {schedule.state === "paused" ? (
              <Play size={14} />
            ) : (
              <Pause size={14} />
            )}
            {schedule.state === "paused" ? "Resume" : "Pause"}
          </button>
          <button
            className="button button-secondary"
            type="button"
            onClick={() => void onRunNow(schedule)}
            disabled={
              busy ||
              schedule.state !== "active" ||
              !schedule.dependencySatisfied
            }
          >
            <RotateCcw size={14} /> Queue now
          </button>
        </div>
      )}

      <section className="scheduler-history scheduler-schedule-history">
        <div className="scheduler-section-heading">
          <h4>Run history</h4>
          <span>{schedule.runs.length}</span>
        </div>
        {schedule.runs.length > 0 ? (
          <ul className="scheduler-history-list">
            {schedule.runs.map((run) => (
              <RunHistoryRow key={run.id} schedule={schedule} run={run} />
            ))}
          </ul>
        ) : (
          <p className="scheduler-history-empty">
            No occurrences recorded. The scheduler will preserve every queued,
            dispatched, skipped, and completed item here.
          </p>
        )}
      </section>
    </section>
  );
}

function RunHistoryRow({
  schedule,
  run,
}: {
  schedule: ScheduledWorkflow;
  run: ScheduledWorkflowRun;
}) {
  const StateIcon =
    run.state === "completed"
      ? CheckCircle2
      : run.state === "skipped" || run.state === "ended"
        ? CircleSlash2
        : run.state === "dispatched"
          ? Workflow
          : Clock3;
  return (
    <li className="scheduler-history-row">
      <span className={`scheduler-history-icon is-${run.state}`}>
        <StateIcon size={14} />
      </span>
      <span>
        <strong>{schedule.name}</strong>
        <small>
          {RUN_STATE_LABELS[run.state] ?? capitalize(run.state)} ·{" "}
          {formatDate(run.queuedAt)}
        </small>
      </span>
      <span>{TRIGGER_LABELS[run.triggerKind] ?? run.triggerKind}</span>
    </li>
  );
}

function TriggerIcon({ trigger }: { trigger: string }) {
  if (trigger === "git_dirty") return <GitBranch size={15} />;
  if (trigger === "workflow_completed") return <Workflow size={15} />;
  return <Clock3 size={15} />;
}

function scheduleSummary(schedule: ScheduledWorkflow) {
  if (!schedule.dependencySatisfied) return "Waiting for prerequisite";
  if (schedule.state === "paused") return "Paused";
  if (schedule.state === "completed") return "One-time trigger recorded";
  return nextTriggerLabel(schedule);
}

function nextTriggerLabel(schedule: ScheduledWorkflow) {
  if (schedule.nextRunAt) return formatDate(schedule.nextRunAt);
  if (schedule.triggerKind === "workflow_completed") {
    return "Next completed workflow";
  }
  if (schedule.triggerKind === "git_dirty") {
    return schedule.lastConditionMet
      ? "Rearms when Git is clean"
      : "Next clean-to-dirty edge";
  }
  return "No future trigger";
}

function formatDate(value: string) {
  return new Intl.DateTimeFormat(undefined, {
    month: "short",
    day: "numeric",
    hour: "numeric",
    minute: "2-digit",
  }).format(new Date(value));
}

function capitalize(value: string) {
  return `${value.charAt(0).toUpperCase()}${value.slice(1)}`;
}
