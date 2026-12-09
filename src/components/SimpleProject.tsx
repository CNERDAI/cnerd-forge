import { confirmAction } from "../modules/core/confirm";
import type { NavigationGuard } from "../modules/core/navigation-guard";
import { useEffect, useState, type RefObject } from "react";
import { Bot, ExternalLink, ScanSearch, Workflow } from "lucide-react";
import { SimpleProjectUpdater } from "./SimpleProjectUpdater";
import type { Project, ProjectSetupFile } from "../modules/core/types";
import { errorMessage } from "../modules/persistence/backend";
import {
  simpleForge,
  type ImportPreview,
  type MasterKind,
  type MasterLibrary,
  type PublishPreview,
  type UpdateKind,
  type UpdateInventory,
} from "../modules/persistence/forge-simple";
import "./SimpleProject.css";

const publishable = new Set(["new", "update", "missing", "current"]);
const statusLabels: Record<string, string> = {
  new: "New in this project",
  update: "Library copy has changed",
  current: "Matches the library copy",
  missing: "Missing from this project",
  edited: "Changed in this project",
  conflict: "File conflict",
  "needs-review": "Needs review",
};

function publishTone(status: string) {
  if (status === "current") return "success";
  if (status === "new") return "info";
  return "warning";
}

function groupFiles(files: ProjectSetupFile[]) {
  const definitions = new Map<string, ProjectSetupFile[]>();
  for (const file of files) {
    const locations = definitions.get(file.name);
    if (locations) locations.push(file);
    else definitions.set(file.name, [file]);
  }
  return definitions;
}

interface MasterChoice {
  id: string;
  kind: MasterKind;
  name: string;
}

interface ReviewedImport {
  kind: "agent" | "skill";
  path: string;
  preview: ImportPreview;
}

interface ReviewedPublish {
  item: MasterChoice;
  preview: PublishPreview;
}

function ScanImportReview({
  preview,
  busy,
  onConfirm,
  onClose,
}: {
  preview: ImportPreview;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  return (
    <section className="simple-editor simple-project-review">
      <header className="simple-editor-header">
        <h5>Review library copy of {preview.name}</h5>
        <p>Confirm to create a separate copy in your Forge library.</p>
      </header>
      <div
        className="simple-editor-body simple-scroll"
        tabIndex={0}
        role="group"
        aria-label="Files to copy"
      >
        <ul className="simple-results">
          {preview.files.map((path) => (
            <li key={path}>
              <code className="simple-path">{path}</code>
            </li>
          ))}
        </ul>
      </div>
      <footer className="simple-actions simple-editor-footer">
        <button
          className="button button-primary"
          type="button"
          disabled={busy}
          onClick={onConfirm}
        >
          Confirm and copy into library
        </button>
        <button
          className="button button-secondary"
          type="button"
          disabled={busy}
          onClick={onClose}
        >
          Close review
        </button>
      </footer>
    </section>
  );
}

function codexHandoff(
  project: Project,
  selected: MasterChoice,
  library: MasterLibrary,
  published: { id: string; path: string; status: string }[],
) {
  const team =
    selected.kind === "team"
      ? library.teams.find(({ id }) => id === selected.id)
      : undefined;
  const memberIds = team
    ? [
        ...team.agents.map(({ sourceId }) => sourceId),
        ...team.skills.map(({ skillId }) => skillId),
      ]
    : [selected.id];
  const paths = published
    .filter(
      ({ id, status }) =>
        memberIds.includes(id) && (status === "current" || status === "update"),
    )
    .map(({ path }) => path);
  return [
    `Project: ${project.name} (${project.workspacePath})`,
    `Use the ${selected.name} ${selected.kind} from this project's Forge publication.`,
    ...(team
      ? [
          `Team agents: ${team.agents.map(({ name, isDefault }) => (isDefault ? `${name} (default)` : name)).join(", ")}.`,
          ...(team.skills.length
            ? [
                `Team skills: ${team.skills.map(({ name, skillId }) => `${name} (${skillId})`).join(", ")}.`,
              ]
            : []),
        ]
      : []),
    ...(paths.length
      ? ["Project files:", ...[...new Set(paths)].map((path) => `- ${path}`)]
      : []),
    "Read the project guidance and the published definitions before starting.",
    "Task: ",
  ].join("\n");
}

export function SimpleProject({
  project,
  library,
  onAdd,
  guard,
  libraryError,
  onRetryLibrary,
  onRefreshLibrary,
  onChanged,
}: {
  project: Project | null;
  library: MasterLibrary | null;
  onAdd: () => void;
  guard: RefObject<NavigationGuard | null>;
  libraryError: string | null;
  onRetryLibrary: () => void;
  onRefreshLibrary: () => Promise<void>;
  onChanged: () => void;
}) {
  const [scan, setScan] = useState<Awaited<
    ReturnType<typeof simpleForge.scanProject>
  > | null>(null);
  const [selection, setSelection] = useState("");
  const [updater, setUpdater] = useState<UpdateKind | null>(null);
  const [updates, setUpdates] = useState<UpdateInventory | null>(null);
  const [importReview, setImportReview] = useState<ReviewedImport | null>(null);
  const [publishInterrupted, setPublishInterrupted] = useState(false);
  const [review, setReview] = useState<ReviewedPublish | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  useEffect(() => {
    const checkNavigation = () => !busy;
    guard.current = checkNavigation;
    return () => {
      if (guard.current === checkNavigation) guard.current = null;
    };
  }, [guard, busy]);

  const choices: MasterChoice[] = [
    ...(library?.agents ?? [])
      .filter((item) => item.state === "active")
      .map(({ id, name }) => ({ id, name, kind: "agent" as const })),
    ...(library?.skills ?? [])
      .filter((item) => item.valid)
      .map(({ masterId: id, name }) => ({ id, name, kind: "skill" as const })),
    ...(library?.teams ?? [])
      .filter((item) => item.valid && item.state !== "archived")
      .map(({ id, name }) => ({ id, name, kind: "team" as const })),
  ];
  const selected = choices.find(
    ({ kind, id }) => selection === `${kind}:${id}`,
  );
  const conflicts = review?.preview.entries.some(
    (entry) => !publishable.has(entry.status),
  );
  const hasChanges = review?.preview.entries.some(
    (entry) => entry.status !== "current",
  );

  if (!project) {
    return (
      <main className="simple-main simple-project simple-scroll simple-project-no-project">
        <div className="simple-empty simple-project-empty">
          <h1>Projects</h1>
          <p>
            Add a project folder to find its agent and skill files and share
            copies with your Forge library.
          </p>
          <button
            className="button button-primary"
            type="button"
            onClick={onAdd}
          >
            Choose project folder
          </button>
        </div>
      </main>
    );
  }
  const { id } = project;
  const needsRecovery = Boolean(publishInterrupted || scan?.recovery_needed);
  const emptyScan =
    scan &&
    !scan.inventory.truncated &&
    scan.inventory.warnings.length === 0 &&
    scan.inventory.guidance.length === 0 &&
    scan.inventory.agents.length === 0 &&
    scan.inventory.skills.length === 0 &&
    scan.published.length === 0;
  const handoff =
    selected && library
      ? codexHandoff(project, selected, library, scan?.published ?? [])
      : null;
  const trackedFiles = new Map(
    scan?.published.map((item) => [`${item.kind}:${item.path}`, item]),
  );

  function previewImport(file: ProjectSetupFile) {
    const { path, kind } = file;
    if (kind !== "agent" && kind !== "skill") return;
    void perform(async () => {
      setImportReview(null);
      setReview(null);
      setImportReview({
        kind,
        path,
        preview: await simpleForge.previewImport(id, kind, path),
      });
    });
  }

  function confirmImport({ kind, path, preview }: ReviewedImport) {
    void perform(async () => {
      setImportReview(null);
      await simpleForge.applyImport(id, kind, path, preview.token);
      onChanged();
      setNotice("Copied to your Forge library.");
      await onRefreshLibrary();
      await refreshUpdates();
    });
  }

  async function refreshUpdates(kind = updater) {
    if (!kind) return null;
    const latest = await simpleForge.listUpdates(id, kind);
    setUpdates(latest);
    return latest;
  }

  async function updaterChanged() {
    onChanged();
    const [latest, ...results] = await Promise.allSettled([
      refreshUpdates(),
      onRefreshLibrary(),
      ...(scan ? [simpleForge.scanProject(id).then(setScan)] : []),
    ]);
    const failure = results.find((result) => result.status === "rejected");
    if (latest.status === "rejected") throw latest.reason;
    if (failure?.status === "rejected") throw failure.reason;
    return latest.value;
  }

  function openUpdater(kind: UpdateKind) {
    if (updater === kind && updates) {
      setUpdater(null);
      setUpdates(null);
      return;
    }
    void perform(async () => {
      setUpdater(kind);
      setUpdates(null);
      setReview(null);
      setImportReview(null);
      await refreshUpdates(kind);
    });
  }

  async function perform(action: () => Promise<void>) {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await action();
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setBusy(false);
    }
  }

  function scanProject() {
    void perform(async () => {
      setReview(null);
      setImportReview(null);
      setScan(await simpleForge.scanProject(id));
      await refreshUpdates();
    });
  }

  return (
    <main className="simple-main simple-project simple-scroll" aria-busy={busy}>
      <header className="simple-project-header">
        <h1>{project.name}</h1>
        <p className="simple-path">{project.workspacePath}</p>
        <p className="simple-intro">
          Keep this project’s agent and skill files in step with your Forge
          library. Find what’s in the folder, compare copies, and choose what to
          update.
        </p>
      </header>
      <div
        className="simple-project-tools simple-card-grid"
        role="group"
        aria-label="Project actions"
      >
        <div className="simple-panel simple-project-tool">
          <button
            className="button button-primary"
            type="button"
            aria-describedby="project-scan-description"
            disabled={busy}
            onClick={scanProject}
          >
            <ScanSearch aria-hidden="true" size={16} />
            Scan project
          </button>
          <p id="project-scan-description">
            Look for guidance, agents, skills, and copies tracked by Forge in
            this folder.
          </p>
        </div>
        {(["agent", "skill"] as const).map((kind) => (
          <div className="simple-panel simple-project-tool" key={kind}>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              aria-expanded={updater === kind}
              aria-controls="project-updater"
              aria-describedby={`project-${kind}-updater-description`}
              onClick={() => openUpdater(kind)}
            >
              {kind === "agent" ? (
                <Bot aria-hidden="true" size={16} />
              ) : (
                <Workflow aria-hidden="true" size={16} />
              )}
              {kind === "agent" ? "Agent Updater" : "Skills Updater"}
            </button>
            <p id={`project-${kind}-updater-description`}>
              {kind === "agent"
                ? "Compare agent instructions with your library, review updates, or copy a project agent into the library."
                : "Compare skill instructions and supporting files, review updates, or copy a project skill into your library."}
            </p>
          </div>
        ))}
        <div className="simple-panel simple-project-tool">
          <button
            className="button button-secondary"
            type="button"
            disabled={busy}
            aria-describedby="project-codex-description"
            onClick={() => void perform(() => simpleForge.openProject(id))}
          >
            <ExternalLink aria-hidden="true" size={16} />
            Open in Codex
          </button>
          <p id="project-codex-description">
            Open this project folder in the Codex desktop app.
          </p>
        </div>
      </div>
      {needsRecovery && (
        <section
          className="simple-section simple-panel simple-project-panel"
          aria-labelledby="project-recovery-title"
        >
          <h2 id="project-recovery-title">Interrupted publish</h2>
          <p>
            Finish copying the approved files or cancel the publish and restore
            files that still match what Forge wrote.
          </p>
          <div className="simple-actions">
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={() =>
                void perform(async () => {
                  setReview(null);
                  const result = await simpleForge.recoverPublish(id);
                  if (result.recovered) onChanged();
                  setPublishInterrupted(false);
                  setScan(await simpleForge.scanProject(id));
                  await refreshUpdates();
                  setNotice(
                    result.recovered
                      ? "Recovered an interrupted publish."
                      : "No interrupted publish found.",
                  );
                })
              }
            >
              Finish interrupted publish
            </button>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={async () => {
                if (
                  !(await confirmAction(
                    "Cancel this publish and restore files that still match the publish? Your other edits will be kept.",
                  ))
                )
                  return;
                void perform(async () => {
                  setReview(null);
                  const result = await simpleForge.cancelPublish(id);
                  if (result.canceled) onChanged();
                  setPublishInterrupted(false);
                  setScan(await simpleForge.scanProject(id));
                  await refreshUpdates();
                  setNotice(
                    result.canceled
                      ? "Canceled the interrupted publish. Other edits were kept."
                      : "No interrupted publish found.",
                  );
                });
              }}
            >
              Cancel interrupted publish
            </button>
          </div>
        </section>
      )}
      {error && (
        <p className="simple-error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p className="simple-notice" role="status">
          {notice}
        </p>
      )}
      <div id="project-updater" hidden={!updater}>
        {updater &&
          (updates ? (
            <SimpleProjectUpdater
              key={updater}
              projectId={id}
              kind={updater}
              inventory={updates}
              busy={busy}
              perform={perform}
              refresh={refreshUpdates}
              changed={updaterChanged}
              notice={setNotice}
            />
          ) : (
            <section className="simple-section simple-panel simple-project-panel">
              <h2>{updater === "agent" ? "Agent updates" : "Skill updates"}</h2>
              {busy && <p role="status">Checking Forge projects…</p>}
            </section>
          ))}
      </div>
      <section
        className="simple-section simple-panel simple-project-panel"
        aria-labelledby="simple-publish-title"
      >
        <h2 id="simple-publish-title">Copy from library to project</h2>
        <p>
          Choose a saved agent, skill, or team to preview which files Forge
          would add or update. Files change only when you confirm.
        </p>
        {libraryError ? (
          <div className="simple-actions">
            <p className="simple-error" role="alert">
              {libraryError}
            </p>
            <button
              className="button button-secondary"
              type="button"
              onClick={onRetryLibrary}
            >
              Retry loading library
            </button>
          </div>
        ) : !library ? (
          <p role="status">Loading your Forge library…</p>
        ) : choices.length === 0 ? (
          <p>Add an agent, skill, or team to your library to copy it here.</p>
        ) : (
          <div className="simple-actions simple-project-copy-controls">
            <label className="simple-field">
              Library item to copy
              <select
                value={selection}
                disabled={busy}
                onChange={(event) => {
                  setSelection(event.target.value);
                  setReview(null);
                }}
              >
                <option value="">Choose a library item</option>
                {choices.map(({ id: choiceId, kind, name }) => (
                  <option
                    key={`${kind}:${choiceId}`}
                    value={`${kind}:${choiceId}`}
                  >
                    {name} ({kind})
                  </option>
                ))}
              </select>
            </label>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy || !selected}
              onClick={() => {
                if (!selected) return;
                void perform(async () => {
                  setReview(null);
                  setImportReview(null);
                  setReview({
                    item: selected,
                    preview: await simpleForge.previewPublish(
                      id,
                      selected.kind,
                      selected.id,
                    ),
                  });
                });
              }}
            >
              Preview project changes…
            </button>
          </div>
        )}
        {review && (
          <section
            className="simple-editor simple-project-review"
            aria-labelledby="simple-preview-title"
          >
            <header className="simple-editor-header">
              <h3 id="simple-preview-title">
                Review project changes for {review.item.name}
              </h3>
              <p>Forge writes these files only when you confirm.</p>
            </header>
            <div
              className="simple-editor-body simple-scroll"
              tabIndex={0}
              role="group"
              aria-label="Project changes"
            >
              {review.preview.entries.length === 0 && <p>No files to copy.</p>}
              <ul className="simple-results">
                {review.preview.entries.map((entry) => (
                  <li key={entry.path}>
                    <div className="simple-project-file-meta">
                      <code className="simple-path">{entry.path}</code>
                      <span
                        className="simple-project-status"
                        data-tone={publishTone(entry.status)}
                      >
                        {statusLabels[entry.status] ?? entry.status}
                      </span>
                    </div>
                    {entry.changes?.length ? (
                      <ul>
                        {entry.changes.map(({ path, status }) => (
                          <li key={path}>
                            <code className="simple-path">{path}</code> ·{" "}
                            {statusLabels[status] ?? status}
                          </li>
                        ))}
                      </ul>
                    ) : (
                      entry.files.length > 0 && (
                        <ul>
                          {entry.files.map((path) => (
                            <li key={path}>
                              <code className="simple-path">{path}</code>
                            </li>
                          ))}
                        </ul>
                      )
                    )}
                    {(entry.before || entry.after) && (
                      <details>
                        <summary>Review contents</summary>
                        <div className="simple-comparison">
                          <div>
                            <h4>Current</h4>
                            {entry.before ? (
                              <pre className="simple-scroll" tabIndex={0}>
                                {entry.before}
                              </pre>
                            ) : (
                              <p>No current content.</p>
                            )}
                          </div>
                          <div>
                            <h4>Proposed</h4>
                            {entry.after ? (
                              <pre className="simple-scroll" tabIndex={0}>
                                {entry.after}
                              </pre>
                            ) : (
                              <p>No proposed content.</p>
                            )}
                          </div>
                        </div>
                      </details>
                    )}
                  </li>
                ))}
              </ul>
              {conflicts && (
                <p>
                  Leave these files in place. Choose a different library item or
                  resolve the reported conflict before publishing.
                </p>
              )}
            </div>
            <footer className="simple-actions simple-editor-footer">
              <button
                className="button button-primary"
                type="button"
                disabled={busy || conflicts || !hasChanges || needsRecovery}
                onClick={() =>
                  void perform(async () => {
                    setReview(null);
                    try {
                      await simpleForge.applyPublish(
                        id,
                        review.item.kind,
                        review.item.id,
                        review.preview.token,
                      );
                    } catch (cause) {
                      const refreshed = await simpleForge
                        .scanProject(id)
                        .catch(() => null);
                      if (refreshed) setScan(refreshed);
                      else setPublishInterrupted(true);
                      throw cause;
                    }
                    onChanged();
                    setNotice("Published to this project.");
                    setScan(await simpleForge.scanProject(id));
                    await refreshUpdates();
                  })
                }
              >
                Confirm and copy to project
              </button>
              <button
                className="button button-secondary"
                type="button"
                disabled={busy}
                onClick={() => setReview(null)}
              >
                Cancel preview
              </button>
            </footer>
          </section>
        )}
      </section>
      {handoff && (
        <details className="simple-section simple-panel simple-project-panel">
          <summary>Codex handoff</summary>
          <p>
            Copy the selected library item to the project before using this
            prompt in Codex.
          </p>
          <label className="simple-field">
            Handoff prompt
            <textarea rows={6} readOnly value={handoff} />
          </label>
          <button
            className="button button-secondary"
            type="button"
            disabled={busy}
            onClick={() =>
              void perform(async () => {
                await navigator.clipboard.writeText(handoff);
                setNotice("Codex handoff copied.");
              })
            }
          >
            Copy handoff
          </button>
        </details>
      )}
      <section className="simple-section" aria-labelledby="simple-scan-title">
        <h2 id="simple-scan-title">Project files</h2>
        {!scan || emptyScan ? (
          <div className="simple-empty simple-project-empty">
            <p>
              {emptyScan
                ? "Scan complete. No guidance, agents, skills, or tracked library copies were found."
                : "Scan this project to see its guidance, agent files, and skill folders."}
            </p>
            <button
              className="button button-secondary"
              type="button"
              disabled={busy}
              onClick={scanProject}
            >
              {emptyScan ? "Scan again" : "Start scan"}
            </button>
          </div>
        ) : (
          <>
            {scan.inventory.warnings.map((warning) => (
              <p key={warning}>{warning}</p>
            ))}
            {scan.inventory.truncated && (
              <p>Scan results reached the inventory limit.</p>
            )}
            {(scan.inventory.agents.length > 0 ||
              scan.inventory.skills.length > 0) && (
              <p id="project-files-copy-description">
                Review a project file before copying it to your library. Forge
                creates the library copy only when you confirm.
              </p>
            )}
            {(
              [
                ["Guidance", scan.inventory.guidance, "file"],
                ["Agents", scan.inventory.agents, "agent"],
                ["Skills", scan.inventory.skills, "skill"],
              ] as const
            ).map(([label, files, unit]) => {
              const definitions = groupFiles(files);
              const locationUnit = unit === "skill" ? "folder" : "file";
              const locationCount = `${files.length} ${locationUnit}${files.length === 1 ? "" : "s"}`;
              const count =
                unit === "file"
                  ? locationCount
                  : `${definitions.size} ${unit}${definitions.size === 1 ? "" : "s"} · ${locationCount}`;
              return (
                <section
                  className="simple-section simple-project-result-group"
                  key={label}
                >
                  <h3 className="simple-project-group-heading">
                    {label}{" "}
                    <span className="simple-project-count">{count}</span>
                  </h3>
                  {files.length === 0 ? (
                    <p>None found.</p>
                  ) : (
                    <ul className="simple-project-cards">
                      {[...definitions].map(([name, locations]) => (
                        <li
                          className="simple-panel simple-project-card"
                          key={name}
                        >
                          <h4>{name}</h4>
                          <ul className="simple-project-locations">
                            {locations.map((file) => {
                              const trackedPath =
                                file.kind === "skill"
                                  ? file.path.replace(/\/SKILL\.md$/, "")
                                  : file.path;
                              const tracked = trackedFiles.get(
                                `${file.kind}:${trackedPath}`,
                              );
                              const status = !file.valid
                                ? { label: "Needs review", tone: "warning" }
                                : tracked
                                  ? {
                                      label:
                                        statusLabels[tracked.status] ??
                                        tracked.status,
                                      tone: publishTone(tracked.status),
                                    }
                                  : file.scope === "linked"
                                    ? { label: "Linked file", tone: "neutral" }
                                    : { label: "Project file", tone: "info" };
                              return (
                                <li key={file.id}>
                                  <div className="simple-project-location">
                                    <div className="simple-project-file-meta">
                                      <code className="simple-path">
                                        {file.path}
                                      </code>
                                      <span
                                        className="simple-project-status"
                                        data-tone={status.tone}
                                      >
                                        {status.label}
                                      </span>
                                    </div>
                                    {file.valid &&
                                      file.scope === "project" &&
                                      (file.kind === "agent" ||
                                        file.kind === "skill") && (
                                        <div className="simple-actions simple-project-row-actions">
                                          <button
                                            className="button button-secondary"
                                            type="button"
                                            disabled={busy}
                                            aria-label={`Copy ${file.name} into my library…`}
                                            aria-describedby="project-files-copy-description"
                                            onClick={() => previewImport(file)}
                                          >
                                            Copy into my library…
                                          </button>
                                        </div>
                                      )}
                                  </div>
                                  {importReview?.path === file.path && (
                                    <ScanImportReview
                                      preview={importReview.preview}
                                      busy={busy}
                                      onConfirm={() =>
                                        confirmImport(importReview)
                                      }
                                      onClose={() => setImportReview(null)}
                                    />
                                  )}
                                </li>
                              );
                            })}
                          </ul>
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              );
            })}
            <section className="simple-section simple-project-result-group">
              <h3 className="simple-project-group-heading">
                Library copies tracked in this project{" "}
                <span className="simple-project-count">
                  {scan.published.length}{" "}
                  {scan.published.length === 1 ? "location" : "locations"}
                </span>
              </h3>
              {scan.published.length === 0 ? (
                <p>Forge is tracking no library copies here.</p>
              ) : (
                <ul className="simple-project-cards">
                  {scan.published.map((item) => (
                    <li
                      className="simple-panel simple-project-card"
                      key={`${item.kind}:${item.id}:${item.path}`}
                    >
                      <div className="simple-project-file-meta">
                        <code className="simple-path">{item.path}</code>
                        <span
                          className="simple-project-status"
                          data-tone={publishTone(item.status)}
                        >
                          {statusLabels[item.status] ?? item.status}
                        </span>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </section>
          </>
        )}
      </section>
    </main>
  );
}
