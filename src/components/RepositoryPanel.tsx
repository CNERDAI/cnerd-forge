import { profileStorage } from "../modules/core/profile-storage";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  Download,
  FileDiff,
  GitCommit,
  LoaderCircle,
  RefreshCw,
  Upload,
  X,
} from "lucide-react";
import type {
  RepositoryDiff,
  RepositoryStatus,
  RepositoryPushSnapshot,
} from "../modules/core/types";
import { StackResizeHandle } from "./StackResizeHandle";

const REPOSITORY_SPLIT_STORAGE_KEY = "cnerd:repository-panel-split";
const DEFAULT_REPOSITORY_SPLIT = 54;
const MIN_REPOSITORY_SPLIT = 24;
const MAX_REPOSITORY_SPLIT = 76;

interface RepositoryPanelProps {
  projectName: string;
  status: RepositoryStatus | null;
  selectedPath: string | null;
  selectedDiff: RepositoryDiff | null;
  loading: boolean;
  busy: boolean;
  error: string | null;
  notice: string | null;
  actionRequest: RepositoryActionRequest | null;
  onRefresh: () => void;
  onSelectPath: (path: string) => void;
  onCommit: (paths: string[], message: string) => Promise<boolean>;
  onPull: () => Promise<boolean>;
  onPush: (snapshot?: RepositoryPushSnapshot) => Promise<boolean>;
}

export interface RepositoryActionRequest {
  id: number;
  projectId: string;
  action: "view" | "commit" | "pull" | "push";
}

export function RepositoryPanel({
  projectName,
  status,
  selectedPath,
  selectedDiff,
  loading,
  busy,
  error,
  notice,
  actionRequest,
  onRefresh,
  onSelectPath,
  onCommit,
  onPull,
  onPush,
}: RepositoryPanelProps) {
  const [selectedPaths, setSelectedPaths] = useState<string[]>([]);
  const [commitMessage, setCommitMessage] = useState("");
  const [confirmation, setConfirmation] = useState<"pull" | "push" | null>(
    null,
  );
  const approvedPush = useRef<RepositoryPushSnapshot | null>(null);
  const openPushConfirmation = useCallback(() => {
    approvedPush.current = status?.pushSnapshot ?? null;
    if (approvedPush.current) setConfirmation("push");
  }, [status]);
  const [repositorySplit, setRepositorySplit] = useState(loadRepositorySplit);
  const commitMessageRef = useRef<HTMLTextAreaElement>(null);
  const remoteActionsRef = useRef<HTMLElement>(null);
  const handledActionRequestRef = useRef(0);

  useEffect(() => {
    const paths = status?.changes.map((change) => change.path) ?? [];
    setSelectedPaths((current) => {
      const retained = current.filter((path) => paths.includes(path));
      return retained.length > 0 || paths.length === 0 ? retained : paths;
    });
  }, [status]);

  useEffect(() => {
    profileStorage.setItem(
      REPOSITORY_SPLIT_STORAGE_KEY,
      String(Math.round(repositorySplit)),
    );
  }, [repositorySplit]);

  useEffect(() => {
    if (
      !actionRequest ||
      !status ||
      actionRequest.projectId !== status.projectId ||
      actionRequest.id === handledActionRequestRef.current
    ) {
      return;
    }
    if (
      actionRequest.action !== "view" &&
      status.changes.length > 0 &&
      (!selectedPath || loading)
    ) {
      return;
    }
    handledActionRequestRef.current = actionRequest.id;
    if (actionRequest.action === "commit") {
      commitMessageRef.current?.scrollIntoView?.({ block: "center" });
      commitMessageRef.current?.focus({ preventScroll: true });
    } else if (actionRequest.action === "pull") {
      remoteActionsRef.current?.scrollIntoView?.({ block: "center" });
      if (status.canPull) setConfirmation("pull");
    } else if (actionRequest.action === "push") {
      remoteActionsRef.current?.scrollIntoView?.({ block: "center" });
      if (status.canPush) openPushConfirmation();
    }
  }, [actionRequest, loading, selectedPath, status, openPushConfirmation]);

  const allSelected = Boolean(
    status?.changes.length && selectedPaths.length === status.changes.length,
  );
  const selectedSet = useMemo(() => new Set(selectedPaths), [selectedPaths]);

  if (loading && !status) {
    return (
      <div className="repository-state repository-loading" role="status">
        <LoaderCircle className="is-spinning" size={18} />
        Inspecting the project repository…
      </div>
    );
  }

  if (error && !status) {
    return (
      <div className="repository-state repository-empty" role="alert">
        <X size={22} aria-hidden="true" />
        <strong>Repository details could not be loaded</strong>
        <span>{error}</span>
        <button
          className="button button-secondary"
          type="button"
          onClick={onRefresh}
        >
          <RefreshCw size={15} aria-hidden="true" />
          Try again
        </button>
      </div>
    );
  }

  if (!status || status.workspaceKind !== "git") {
    return (
      <div className="repository-state repository-empty">
        <FileDiff size={22} aria-hidden="true" />
        <strong>Git is not enabled for this folder</strong>
        <span>
          Repository status and synchronization are available after the folder
          is initialized or cloned with Git.
        </span>
      </div>
    );
  }

  const togglePath = (path: string) => {
    setSelectedPaths((current) =>
      current.includes(path)
        ? current.filter((candidate) => candidate !== path)
        : [...current, path],
    );
  };

  const commitSelected = async () => {
    if (await onCommit(selectedPaths, commitMessage)) {
      setCommitMessage("");
    }
  };

  const confirmRemoteAction = async () => {
    if (
      confirmation === "push" &&
      (!approvedPush.current ||
        JSON.stringify(approvedPush.current) !==
          JSON.stringify(status.pushSnapshot))
    ) {
      setConfirmation(null);
      return;
    }
    const succeeded =
      confirmation === "push"
        ? await onPush(approvedPush.current!)
        : await onPull();
    if (succeeded) setConfirmation(null);
  };

  return (
    <div className="repository-panel">
      <div
        className="repository-panel-upper"
        style={{ flexBasis: `${repositorySplit}%` }}
      >
        <header className="repository-panel-header">
          <div>
            <span className="repository-eyebrow">
              Current project repository
            </span>
            <h2>{projectName}</h2>
            <p>Shared by every session using this project folder.</p>
          </div>
          <button
            className="icon-button has-tooltip tooltip-right"
            type="button"
            onClick={onRefresh}
            disabled={loading || busy}
            aria-label="Refresh repository status"
            data-tooltip="Refresh repository status"
          >
            <RefreshCw className={loading ? "is-spinning" : ""} size={15} />
          </button>
        </header>

        <section className="repository-summary" aria-label="Repository summary">
          <div>
            <span>Local branch</span>
            <strong>
              {status.detached ? `Detached · ${status.branch}` : status.branch}
            </strong>
          </div>
          <div>
            <span>Remote branch</span>
            <strong>{status.upstream ?? "Not configured"}</strong>
          </div>
          <div>
            <span>Working changes</span>
            <strong className={status.dirty ? "text-warning" : "text-success"}>
              {status.dirty
                ? `${status.changedFileCount} ${status.changedFileCount === 1 ? "file" : "files"}`
                : "Clean"}
            </strong>
          </div>
          <div>
            <span>Synchronization</span>
            <strong>
              {status.upstream
                ? `${status.ahead} ahead · ${status.behind} behind`
                : "Local only"}
            </strong>
          </div>
        </section>

        <div
          className="repository-line-totals"
          aria-label="Repository line changes"
        >
          <span className="diff-add">+{status.additions.toLocaleString()}</span>
          <span className="diff-remove">
            −{status.deletions.toLocaleString()}
          </span>
          {status.untrackedFileCount > 0 && (
            <span>{status.untrackedFileCount} untracked</span>
          )}
          {status.stagedFileCount > 0 && (
            <span>{status.stagedFileCount} staged</span>
          )}
        </div>

        {status.conflictedFileCount > 0 && (
          <div className="repository-message is-warning" role="alert">
            <AlertTriangle size={15} aria-hidden="true" />
            Resolve {status.conflictedFileCount} conflicting
            {status.conflictedFileCount === 1 ? " file" : " files"} in the
            terminal before committing, pulling, or pushing.
          </div>
        )}
        {error && (
          <div className="repository-message is-error" role="alert">
            <X size={15} aria-hidden="true" />
            {error}
          </div>
        )}
        {notice && (
          <div className="repository-message is-success" role="status">
            <Check size={15} aria-hidden="true" />
            {notice}
          </div>
        )}

        <section
          className="repository-changes"
          aria-labelledby="repository-changes-title"
        >
          <div className="repository-section-heading">
            <div>
              <h3 id="repository-changes-title">Changed files</h3>
              <span>{selectedPaths.length} selected for commit</span>
            </div>
            {status.changes.length > 0 && (
              <label className="repository-select-all">
                <input
                  type="checkbox"
                  checked={allSelected}
                  onChange={() =>
                    setSelectedPaths(
                      allSelected
                        ? []
                        : status.changes.map((change) => change.path),
                    )
                  }
                />
                Select all
              </label>
            )}
          </div>

          {status.changes.length > 0 ? (
            <div className="repository-file-list">
              {status.changes.map((change) => (
                <div
                  className={`repository-file-row${selectedPath === change.path ? " is-active" : ""}`}
                  key={change.path}
                >
                  <label aria-label={`Select ${change.path} for commit`}>
                    <input
                      type="checkbox"
                      checked={selectedSet.has(change.path)}
                      onChange={() => togglePath(change.path)}
                    />
                  </label>
                  <button
                    type="button"
                    onClick={() => onSelectPath(change.path)}
                  >
                    <span className="repository-file-copy">
                      <strong title={change.path}>{change.path}</strong>
                      <small>
                        {change.status}
                        {change.staged ? " · staged" : ""}
                        {change.unstaged && !change.untracked
                          ? " · unstaged"
                          : ""}
                      </small>
                    </span>
                    <span
                      className="repository-file-stats"
                      aria-label={`${change.additions} additions and ${change.deletions} deletions`}
                    >
                      <span className="diff-add">+{change.additions}</span>
                      <span className="diff-remove">−{change.deletions}</span>
                    </span>
                  </button>
                </div>
              ))}
              {status.truncated && (
                <p className="repository-truncated">
                  Showing the first {status.changes.length} changed files. Use
                  the terminal for the complete list.
                </p>
              )}
            </div>
          ) : (
            <div className="repository-state repository-clean">
              <Check size={18} aria-hidden="true" />
              <strong>Working tree is clean</strong>
              <span>There are no local files waiting to be committed.</span>
            </div>
          )}
        </section>
      </div>

      <StackResizeHandle
        label="Resize repository files and details"
        value={repositorySplit}
        min={MIN_REPOSITORY_SPLIT}
        max={MAX_REPOSITORY_SPLIT}
        defaultValue={DEFAULT_REPOSITORY_SPLIT}
        onResize={setRepositorySplit}
      />

      <div className="repository-panel-lower">
        {selectedPath && (
          <section
            className="repository-diff-section"
            aria-labelledby="repository-diff-title"
          >
            <div className="repository-section-heading">
              <div>
                <h3 id="repository-diff-title">File diff</h3>
                <span title={selectedPath}>{selectedPath}</span>
              </div>
            </div>
            {loading && !selectedDiff ? (
              <div
                className="repository-state repository-loading"
                role="status"
              >
                <LoaderCircle className="is-spinning" size={16} />
                Loading file changes…
              </div>
            ) : selectedDiff?.diff ? (
              <pre
                className="diff-view repository-diff"
                aria-label={`Changes in ${selectedPath}`}
              >
                <code>
                  {selectedDiff.diff.split("\n").map((line, index) => (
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
              <div className="repository-state repository-empty">
                <FileDiff size={18} aria-hidden="true" />
                No text diff is available for this file.
              </div>
            )}
          </section>
        )}

        <section
          className="repository-commit"
          aria-labelledby="repository-commit-title"
        >
          <div className="repository-section-heading">
            <div>
              <h3 id="repository-commit-title">Commit selected files</h3>
              <span>
                Creates a local Git commit. It does not push to the remote.
              </span>
            </div>
          </div>
          <label>
            <span>Commit message</span>
            <textarea
              ref={commitMessageRef}
              value={commitMessage}
              onChange={(event) => setCommitMessage(event.currentTarget.value)}
              placeholder="Describe this change"
              rows={3}
              maxLength={500}
              disabled={busy}
            />
          </label>
          <button
            className="button button-secondary"
            type="button"
            onClick={() => void commitSelected()}
            disabled={
              busy ||
              !status.canCommit ||
              selectedPaths.length === 0 ||
              !commitMessage.trim()
            }
          >
            {busy ? (
              <LoaderCircle className="is-spinning" size={15} />
            ) : (
              <GitCommit size={15} />
            )}
            Commit {selectedPaths.length || "selected"}
          </button>
        </section>

        <section
          ref={remoteActionsRef}
          className="repository-remote-actions"
          aria-labelledby="repository-remote-title"
        >
          <div className="repository-section-heading">
            <div>
              <h3 id="repository-remote-title">Remote synchronization</h3>
              <span>
                {status.upstream
                  ? `Configured upstream: ${status.upstream}`
                  : "Configure an upstream branch in the terminal before synchronizing."}
              </span>
            </div>
          </div>
          <div className="repository-action-row">
            <button
              className="button button-secondary"
              type="button"
              onClick={() => setConfirmation("pull")}
              disabled={!status.canPull || busy}
              title={
                status.dirty
                  ? "Commit or clear local changes before pulling"
                  : !status.upstream
                    ? "No upstream branch is configured"
                    : undefined
              }
            >
              <Download size={15} />
              Pull
            </button>
            <button
              className="button button-primary"
              type="button"
              onClick={openPushConfirmation}
              disabled={!status.canPush || !status.pushSnapshot || busy}
              title={
                !status.upstream
                  ? "No upstream branch is configured"
                  : status.behind > 0
                    ? "Pull and review newer remote commits first"
                    : status.ahead === 0
                      ? "No local commits are ready to push"
                      : undefined
              }
            >
              <Upload size={15} />
              Push {status.ahead || "commits"}
            </button>
          </div>
        </section>

        {confirmation && (
          <div
            className="repository-confirmation"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="repository-confirmation-title"
          >
            <div>
              <AlertTriangle size={18} aria-hidden="true" />
              <div>
                <strong id="repository-confirmation-title">
                  {confirmation === "push"
                    ? `Push ${status.ahead} ${status.ahead === 1 ? "commit" : "commits"}?`
                    : `Pull from ${status.upstream}?`}
                </strong>
                <p>
                  {confirmation === "push"
                    ? `${approvedPush.current?.branch} will be pushed to ${approvedPush.current?.upstream}. Commit ${approvedPush.current?.headOid.slice(0, 12)}. Uncommitted files remain local.`
                    : "CNERD will allow only a fast-forward update and will stop instead of creating a merge commit."}
                </p>
              </div>
            </div>
            <div className="repository-confirmation-actions">
              <button
                className="button button-secondary"
                type="button"
                onClick={() => setConfirmation(null)}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                className="button button-primary"
                type="button"
                onClick={() => void confirmRemoteAction()}
                disabled={busy}
              >
                {busy ? (
                  <LoaderCircle className="is-spinning" size={15} />
                ) : null}
                {confirmation === "push" ? "Approve push" : "Approve pull"}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function loadRepositorySplit() {
  const stored = Number(profileStorage.getItem(REPOSITORY_SPLIT_STORAGE_KEY));
  return Number.isFinite(stored) &&
    stored >= MIN_REPOSITORY_SPLIT &&
    stored <= MAX_REPOSITORY_SPLIT
    ? stored
    : DEFAULT_REPOSITORY_SPLIT;
}

function diffLineClass(line: string): string {
  if (line.startsWith("+++ ") || line.startsWith("--- ")) return "diff-file";
  if (line.startsWith("@@")) return "diff-hunk";
  if (line.startsWith("+")) return "diff-add";
  if (line.startsWith("-")) return "diff-remove";
  return "diff-context";
}
