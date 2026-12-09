import { confirmAction } from "../modules/core/confirm";
import { useEffect, useRef, useState } from "react";
import { errorMessage } from "../modules/persistence/backend";
import type { RuntimeModel } from "../modules/core/types";
import {
  simpleForge,
  type ImportPreview,
  type ModelReview,
  type UpdateAction,
  type UpdateCopy,
  type UpdateInventory,
  type UpdateKind,
  type UpdateMaster,
  type UpdatePreview,
  type UpdateStatus,
  type UpdateTarget,
} from "../modules/persistence/forge-simple";

const labels: Record<UpdateStatus, string> = {
  current: "Files match the library copy",
  update: "Library copy has changed",
  edited: "Project copy has changed",
  conflict: "Project and library copies have both changed",
  missing: "Tracked copy is missing from the project",
  "shared-version": "Files match and Forge’s tracking record needs updating",
  match: "Same name in your library — compare to check",
  independent: "Only in this project",
  "needs-review": "Check the details before making changes",
};

const groups = [
  { id: "attention", title: "Needs attention" },
  { id: "project-copies", title: "Available to copy into your library" },
  { id: "matching", title: "Matches your library" },
] as const;
type GroupId = (typeof groups)[number]["id"];

function copyKey(copy: UpdateCopy) {
  return JSON.stringify([copy.projectId, copy.path]);
}

function statusGroup(copy: UpdateCopy, leftIndependent: boolean): GroupId {
  if (copy.needsRecovery) return "attention";
  if (copy.status === "current") return "matching";
  if (copy.status === "independent" || leftIndependent) return "project-copies";
  return "attention";
}

function targetFor(kind: UpdateKind, copy: UpdateCopy, master: UpdateMaster) {
  return {
    projectId: copy.projectId,
    path: copy.path,
    kind,
    masterId: master.id,
  };
}

interface ReviewedCopy {
  copy: UpdateCopy;
  target: UpdateTarget;
  preview: UpdatePreview;
}

interface PublishSelection {
  master: UpdateMaster;
  copies: ReviewedCopy[];
  selected: string[];
  errors: string[];
}

type Review =
  | { type: "copy"; item: ReviewedCopy }
  | { type: "import"; copy: UpdateCopy; preview: ImportPreview }
  | { type: "publish"; batch: PublishSelection }
  | {
      type: "ai";
      master: UpdateMaster;
      models: RuntimeModel[];
      result?: ModelReview;
    };

function Comparison({ preview }: { preview: UpdatePreview }) {
  const matches = preview.files.every(({ status }) => status === "current");
  const fileLabels: Record<string, string> = {
    added: "Only in the library copy",
    missing: "Missing from the project",
    changed: "Copies differ",
    current: "Copies match",
    removed: "Only in the project copy",
  };
  return (
    <>
      <p className="simple-path">Forge library copy · {preview.masterPath}</p>
      <p className="simple-path">Project path · {preview.projectPath}</p>
      <p>
        {matches
          ? "The files match your library."
          : "The files differ from your library."}
      </p>
      <ul className="simple-results">
        {preview.files.map((file) => (
          <li key={file.path}>
            <details>
              <summary>
                <code className="simple-path">{file.path}</code> ·{" "}
                {fileLabels[file.status] ?? file.status}
              </summary>
              <div className="simple-comparison">
                <div>
                  <h4>Project copy</h4>
                  {file.projectMode !== null && (
                    <p>Permissions {file.projectMode.toString(8)}</p>
                  )}
                  {file.project === null ? (
                    <p>Text preview unavailable.</p>
                  ) : (
                    <pre className="simple-scroll" tabIndex={0}>
                      {file.project}
                    </pre>
                  )}
                </div>
                <div>
                  <h4>Forge library copy</h4>
                  {file.masterMode !== null && (
                    <p>Permissions {file.masterMode.toString(8)}</p>
                  )}
                  {file.master === null ? (
                    <p>Text preview unavailable.</p>
                  ) : (
                    <pre className="simple-scroll" tabIndex={0}>
                      {file.master}
                    </pre>
                  )}
                </div>
              </div>
            </details>
          </li>
        ))}
      </ul>
    </>
  );
}

export function SimpleProjectUpdater({
  projectId,
  kind,
  inventory,
  busy,
  perform,
  refresh,
  changed,
  notice,
}: {
  projectId: string;
  kind: UpdateKind;
  inventory: UpdateInventory;
  busy: boolean;
  perform: (work: () => Promise<void>) => Promise<void>;
  refresh: () => Promise<UpdateInventory | null>;
  changed: () => Promise<UpdateInventory | null>;
  notice: (value: string) => void;
}) {
  const [review, setReview] = useState<Review | null>(null);
  const [model, setModel] = useState("");
  const [importName, setImportName] = useState("");
  const [dismissed, setDismissed] = useState<string[]>([]);
  const [outcomes, setOutcomes] = useState<string[]>([]);
  const reviewRef = useRef<HTMLElement>(null);
  const reviewType = review?.type;
  useEffect(() => {
    if (reviewType) reviewRef.current?.focus();
  }, [reviewType]);

  const writable = inventory.writable;
  const eligible = (master: UpdateMaster, latest = inventory) =>
    latest.copies.filter(
      (copy) =>
        !copy.needsRecovery &&
        copy.masters.some(({ id }) => id === master.id) &&
        (copy.status === "update" || copy.status === "missing"),
    );
  const masters = new Map<string, UpdateMaster>();
  for (const copy of inventory.copies) {
    if (dismissed.includes(copyKey(copy))) continue;
    for (const master of copy.masters) masters.set(master.id, master);
  }

  const definitions = new Map<string, UpdateCopy[]>();
  for (const copy of inventory.copies) {
    const locations = definitions.get(copy.name);
    if (locations) locations.push(copy);
    else definitions.set(copy.name, [copy]);
  }
  const groupedDefinitions: Record<GroupId, UpdateCopy[][]> = {
    attention: [],
    "project-copies": [],
    matching: [],
  };
  for (const locations of definitions.values()) {
    const locationGroups = locations.map((copy) =>
      statusGroup(copy, dismissed.includes(copyKey(copy))),
    );
    const group = groups.find(({ id }) => locationGroups.includes(id));
    if (group) groupedDefinitions[group.id].push(locations);
  }

  async function openCopy(
    copy: UpdateCopy,
    master: UpdateMaster,
  ): Promise<ReviewedCopy> {
    const target = targetFor(kind, copy, master);
    const preview = await simpleForge.previewUpdate(target);
    return { copy: { ...copy, status: preview.status }, target, preview };
  }

  function showCopy(copy: UpdateCopy, master: UpdateMaster) {
    void perform(async () => {
      setReview(null);
      setReview({ type: "copy", item: await openCopy(copy, master) });
    });
  }

  async function reviewDestinations(master: UpdateMaster, latest = inventory) {
    setOutcomes([]);
    setReview(null);
    const candidates = eligible(master, latest);
    const results = await Promise.allSettled(
      candidates.map(async (copy) => {
        const item = await openCopy(copy, master);
        if (!["update", "missing"].includes(item.preview.status)) {
          throw new Error("Status changed. Review this copy individually.");
        }
        return item;
      }),
    );
    const copies: ReviewedCopy[] = [];
    const errors: string[] = [];
    results.forEach((result, index) => {
      if (result.status === "fulfilled") copies.push(result.value);
      else
        errors.push(
          `${candidates[index].projectName} · ${errorMessage(result.reason)}`,
        );
    });
    setReview({
      type: "publish",
      batch: { master, copies, selected: [], errors },
    });
  }

  function openPublish(master: UpdateMaster) {
    void perform(() => reviewDestinations(master));
  }

  function changeCopy(
    item: ReviewedCopy,
    action: UpdateAction,
    completion: string,
  ) {
    void perform(async () => {
      setReview(null);
      let result;
      try {
        result = await simpleForge.applyUpdate(
          item.target,
          item.preview.token,
          action,
        );
      } catch (cause) {
        await refresh().catch(() => undefined);
        throw cause;
      }
      notice(result.warning ?? completion);
      await changed();
    });
  }

  function publish(batch: PublishSelection) {
    void perform(async () => {
      setReview(null);
      const results: string[] = [];
      for (const { copy, target, preview } of batch.copies) {
        if (!batch.selected.includes(copyKey(copy))) continue;
        const prefix = `${copy.projectName} · ${copy.path}`;
        try {
          await simpleForge.applyUpdate(target, preview.token, "publish");
          results.push(`${prefix} · Published`);
        } catch (cause) {
          results.push(`${prefix} · ${errorMessage(cause)}`);
        }
      }
      setOutcomes(results);
      await changed();
    });
  }

  function startAi(master: UpdateMaster) {
    void perform(async () => {
      setReview(null);
      const models = await simpleForge.listModels();
      setModel(
        models.find(({ isDefault }) => isDefault)?.id ?? models[0]?.id ?? "",
      );
      setReview({ type: "ai", master, models });
    });
  }

  const closeReview = review && (
    <button
      type="button"
      className="button button-secondary"
      disabled={busy}
      onClick={() => setReview(null)}
    >
      {review.type === "ai" && review.result?.proposal
        ? "Decline proposal"
        : "Close review"}
    </button>
  );
  const checkAgain = (
    <button
      type="button"
      className="button button-secondary"
      disabled={busy}
      onClick={() =>
        void perform(async () => {
          await refresh();
        })
      }
    >
      Check again
    </button>
  );

  return (
    <section
      className="simple-section simple-updater"
      aria-labelledby="project-updater-title"
    >
      <header className="simple-panel simple-project-panel simple-project-updater-header">
        <h2 id="project-updater-title">
          {kind === "agent" ? "Agent updates" : "Skill updates"}
        </h2>
        <p>
          Compare {kind === "agent" ? "agent files" : "skill folders"} with your
          Forge library and choose whether to copy a library version to a
          project or save a project version to the library.
        </p>
        <p id="project-updater-review-description">
          Results include this project and copies with the same name in your
          other Forge projects. Changes require your confirmation after review.
        </p>
        {!writable && <p>Updating tracked copies is available on macOS.</p>}
        {inventory.warnings.length > 0 && (
          <details>
            <summary>Scan warnings ({inventory.warnings.length})</summary>
            <ul>
              {inventory.warnings.map((warning, index) => (
                <li key={index}>{warning}</li>
              ))}
            </ul>
          </details>
        )}
      </header>
      {outcomes.length > 0 && (
        <div
          className="simple-section simple-panel simple-project-panel"
          role="status"
        >
          <h3>Project update results</h3>
          <ul>
            {outcomes.map((result, index) => (
              <li key={index}>{result}</li>
            ))}
          </ul>
        </div>
      )}
      {review && (
        <section
          className="simple-editor simple-project-review simple-updater-review"
          tabIndex={-1}
          ref={reviewRef}
          aria-label="Review update"
        >
          {review.type === "copy" && (
            <>
              <header className="simple-editor-header">
                <h3>
                  Compare {review.item.copy.name} in{" "}
                  {review.item.copy.projectName}
                </h3>
                <p>Forge applies your choice only when you confirm it below.</p>
              </header>
              <div
                className="simple-editor-body simple-scroll"
                tabIndex={0}
                role="group"
                aria-label="Review details"
              >
                <Comparison preview={review.item.preview} />
                {review.item.copy.status === "match" && (
                  <p>
                    Confirm tracking to pair this project copy with the library
                    copy. You can choose which version to use after linking if
                    the files differ.
                  </p>
                )}
                {review.item.copy.status === "conflict" && (
                  <p>
                    Each side changed since the last shared version. Choose
                    which version to use.
                  </p>
                )}
                {["edited", "conflict", "needs-review"].includes(
                  review.item.copy.status,
                ) && (
                  <p>
                    Replace the project copy with the library version or, where
                    available, save the project version in your library.
                  </p>
                )}
              </div>
              <footer className="simple-actions simple-editor-footer">
                {review.item.copy.status === "match" && (
                  <>
                    <button
                      type="button"
                      className="button button-primary"
                      disabled={
                        busy || !writable || review.item.copy.needsRecovery
                      }
                      onClick={() =>
                        changeCopy(
                          review.item,
                          "link",
                          "Forge is now tracking this project copy against your library.",
                        )
                      }
                    >
                      Confirm and track this copy
                    </button>
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={busy}
                      onClick={() => {
                        setDismissed((previous) => [
                          ...previous,
                          copyKey(review.item.copy),
                        ]);
                        setReview(null);
                      }}
                    >
                      Leave this copy unlinked
                    </button>
                  </>
                )}
                {["edited", "conflict", "needs-review"].includes(
                  review.item.copy.status,
                ) && (
                  <>
                    {review.item.copy.canPromote && (
                      <button
                        type="button"
                        className="button button-secondary"
                        disabled={
                          busy || !writable || review.item.copy.needsRecovery
                        }
                        onClick={() =>
                          changeCopy(
                            review.item,
                            "promote",
                            "Project changes saved as a new version in your library.",
                          )
                        }
                      >
                        Confirm and save project version to library
                      </button>
                    )}
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={
                        busy || !writable || review.item.copy.needsRecovery
                      }
                      onClick={() =>
                        changeCopy(
                          review.item,
                          "replace",
                          "Library version copied to the project.",
                        )
                      }
                    >
                      Confirm and replace project copy
                    </button>
                  </>
                )}
                {["update", "missing"].includes(review.item.copy.status) && (
                  <button
                    type="button"
                    className="button button-primary"
                    disabled={busy || !writable}
                    aria-describedby="project-updater-review-description"
                    onClick={() => {
                      const master = review.item.copy.masters.find(
                        ({ id }) => id === review.item.target.masterId,
                      );
                      if (master) openPublish(master);
                    }}
                  >
                    Choose projects to update…
                  </button>
                )}
                {review.item.copy.status === "shared-version" && (
                  <button
                    type="button"
                    className="button button-secondary"
                    disabled={
                      busy || !writable || review.item.copy.needsRecovery
                    }
                    onClick={() =>
                      changeCopy(
                        review.item,
                        "record-shared-version",
                        "Forge’s tracking record is up to date.",
                      )
                    }
                  >
                    Confirm and update tracking record
                  </button>
                )}
                {closeReview}
              </footer>
            </>
          )}
          {review.type === "publish" && (
            <>
              <header className="simple-editor-header">
                <h3>Copy {review.batch.master.name} to projects</h3>
                <p>
                  Select where to copy the library version. Forge writes to the
                  selected paths when you confirm.
                </p>
              </header>
              <div
                className="simple-editor-body simple-scroll"
                tabIndex={0}
                role="group"
                aria-label="Review details"
              >
                {review.batch.errors.map((error, index) => (
                  <p key={index} role="alert">
                    {error}
                  </p>
                ))}
                <ul className="simple-results">
                  {review.batch.copies.map(({ copy, preview }) => {
                    const key = copyKey(copy);
                    return (
                      <li key={key}>
                        <label
                          className={`simple-tile simple-project-target${review.batch.selected.includes(key) ? " is-selected" : ""}`}
                        >
                          <input
                            type="checkbox"
                            disabled={busy}
                            checked={review.batch.selected.includes(key)}
                            onChange={(event) => {
                              const selected = event.target.checked
                                ? [...review.batch.selected, key]
                                : review.batch.selected.filter(
                                    (item) => item !== key,
                                  );
                              setReview({
                                ...review,
                                batch: { ...review.batch, selected },
                              });
                            }}
                          />{" "}
                          <span>
                            {copy.projectName}{" "}
                            <code className="simple-path">{copy.path}</code>
                          </span>
                        </label>
                        <Comparison preview={preview} />
                      </li>
                    );
                  })}
                </ul>
              </div>
              <footer className="simple-actions simple-editor-footer">
                <button
                  type="button"
                  className="button button-primary"
                  disabled={
                    busy || !writable || review.batch.selected.length === 0
                  }
                  onClick={() => publish(review.batch)}
                >
                  Confirm and update selected projects
                </button>
                {closeReview}
              </footer>
            </>
          )}
          {review.type === "import" && (
            <>
              <header className="simple-editor-header">
                <h3>Review library copy of {review.preview.name}</h3>
                <p>Confirm to create a separate copy in your Forge library.</p>
              </header>
              <div
                className="simple-editor-body simple-scroll"
                tabIndex={0}
                role="group"
                aria-label="Review details"
              >
                <p>
                  Copy from {review.copy.projectName} ·{" "}
                  <code className="simple-path">{review.copy.path}</code>
                </p>
                <ul className="simple-results">
                  {review.preview.files.map((file) => (
                    <li key={file}>
                      <code className="simple-path">{file}</code>
                    </li>
                  ))}
                </ul>
                <label className="simple-field">
                  Name in your library
                  <input
                    value={importName}
                    disabled={busy}
                    onChange={(event) => setImportName(event.target.value)}
                  />
                </label>
              </div>
              <footer className="simple-actions simple-editor-footer">
                <button
                  type="button"
                  className="button button-primary"
                  disabled={
                    busy ||
                    !importName.trim() ||
                    (kind === "skill" && !writable)
                  }
                  onClick={() =>
                    void perform(async () => {
                      setReview(null);
                      await simpleForge.applyImport(
                        review.copy.projectId,
                        kind,
                        review.copy.path,
                        review.preview.token,
                        importName.trim(),
                      );
                      notice("Copied to your Forge library.");
                      await changed();
                    })
                  }
                >
                  Confirm and copy into library
                </button>
                {closeReview}
              </footer>
            </>
          )}
          {review.type === "ai" && (
            <>
              <header className="simple-editor-header">
                <h3>Review {review.master.name} with AI</h3>
                <p>
                  The model can suggest changes. You decide whether to save them
                  to your library.
                </p>
              </header>
              <div
                className="simple-editor-body simple-scroll"
                tabIndex={0}
                role="group"
                aria-label="Review details"
              >
                {review.models.length === 0 ? (
                  <p>No Codex models are available.</p>
                ) : (
                  <div className="simple-actions">
                    <label className="simple-field">
                      Model
                      <select
                        value={model}
                        disabled={busy}
                        onChange={(event) => {
                          setModel(event.target.value);
                          setReview({ ...review, result: undefined });
                        }}
                      >
                        {review.models.map(({ id, displayName }) => (
                          <option key={id} value={id}>
                            {displayName}
                          </option>
                        ))}
                      </select>
                    </label>
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={busy || !model}
                      onClick={() =>
                        void perform(async () => {
                          setReview({ ...review, result: undefined });
                          const result = await simpleForge.reviewModel(
                            model,
                            kind,
                            review.master.id,
                          );
                          setReview({ ...review, result });
                        })
                      }
                    >
                      Review saved version
                    </button>
                  </div>
                )}
                {review.result && (
                  <p role="status">{review.result.rationale}</p>
                )}
                {review.result?.proposal && (
                  <>
                    <h4>Proposed instructions</h4>
                    <pre className="simple-scroll" tabIndex={0}>
                      {review.result.proposal.instructions}
                    </pre>
                  </>
                )}
              </div>
              <footer className="simple-actions simple-editor-footer">
                {review.result?.proposal && (
                  <button
                    type="button"
                    className="button button-primary"
                    disabled={busy || !review.result.base_version}
                    onClick={() =>
                      void perform(async () => {
                        const proposal = review.result?.proposal;
                        const version = review.result?.base_version;
                        if (!proposal || !version) return;
                        if (kind === "agent")
                          await simpleForge.saveAgent(
                            review.master.id,
                            Number(version),
                            proposal,
                          );
                        else
                          await simpleForge.saveSkill(
                            review.master.id,
                            version,
                            proposal.name,
                            proposal.instructions,
                          );
                        setReview(null);
                        notice(
                          "AI proposal saved as a new version in your library.",
                        );
                        const latest = await changed();
                        if (
                          latest &&
                          eligible(review.master, latest).length > 0
                        ) {
                          await reviewDestinations(review.master, latest);
                        }
                      })
                    }
                  >
                    Confirm and save proposal to library
                  </button>
                )}
                {closeReview}
              </footer>
            </>
          )}
        </section>
      )}
      {(definitions.size === 0 ||
        (groupedDefinitions.attention.length === 0 &&
          groupedDefinitions["project-copies"].length === 0)) && (
        <div className="simple-empty simple-project-empty">
          <p>
            {definitions.size === 0
              ? `No ${kind === "agent" ? "agents" : "skills"} to compare were found in this project.`
              : "The tracked copies match your library. No file updates are needed."}
          </p>
          {checkAgain}
        </div>
      )}
      {groups.map(({ id, title }) => {
        const entries = groupedDefinitions[id];
        if (entries.length === 0) return null;
        const locations = entries.reduce(
          (count, copies) => count + copies.length,
          0,
        );
        const unit = kind === "skill" ? "folder" : "file";
        return (
          <section
            className="simple-section simple-project-result-group"
            key={id}
            aria-labelledby={`project-update-${id}`}
          >
            <h3
              className="simple-project-group-heading"
              id={`project-update-${id}`}
            >
              {title}{" "}
              <span className="simple-project-count">
                {entries.length} {kind}
                {entries.length === 1 ? "" : "s"} · {locations} {unit}
                {locations === 1 ? "" : "s"}
              </span>
            </h3>
            <ul className="simple-project-cards">
              {entries.map((copies) => (
                <li
                  className="simple-panel simple-project-card"
                  key={copies[0].name}
                >
                  <h4>{copies[0].name}</h4>
                  <ul className="simple-project-locations">
                    {copies.map((copy) => {
                      const leftIndependent =
                        dismissed.includes(copyKey(copy)) &&
                        copy.status === "match";
                      const group = statusGroup(copy, leftIndependent);
                      const tone =
                        group === "attention"
                          ? "warning"
                          : group === "matching"
                            ? "success"
                            : "info";
                      return (
                        <li
                          key={copyKey(copy)}
                          className="simple-project-location"
                        >
                          <div className="simple-project-file-meta">
                            <div>
                              <div className="simple-project-location-project">
                                {copy.projectName}
                                {copy.projectId === projectId &&
                                  " · This project"}
                              </div>
                              <code className="simple-path">{copy.path}</code>
                            </div>
                            <span
                              className="simple-project-status"
                              data-tone={tone}
                            >
                              {leftIndependent
                                ? "You chose to leave this copy unlinked"
                                : labels[copy.status]}
                            </span>
                          </div>
                          {copy.issue && (
                            <p className="simple-project-location-note">
                              {copy.issue}
                            </p>
                          )}
                          {copy.needsRecovery && (
                            <p className="simple-project-location-note">
                              A publish was interrupted. Finish copying the
                              approved files or cancel to restore files that
                              still match what Forge wrote.
                            </p>
                          )}
                          <div className="simple-actions simple-project-row-actions">
                            {copy.needsRecovery && (
                              <>
                                <button
                                  type="button"
                                  className="button button-secondary"
                                  disabled={busy || !writable}
                                  onClick={() =>
                                    void perform(async () => {
                                      await simpleForge.recoverPublish(
                                        copy.projectId,
                                      );
                                      notice(
                                        `Recovered publish in ${copy.projectName}.`,
                                      );
                                      await changed();
                                    })
                                  }
                                >
                                  Finish interrupted publish
                                </button>
                                <button
                                  type="button"
                                  className="button button-secondary"
                                  disabled={busy || !writable}
                                  onClick={async () => {
                                    if (
                                      !(await confirmAction(
                                        `Cancel the interrupted publish in ${copy.projectName} and restore files that still match what Forge wrote?`,
                                      ))
                                    )
                                      return;
                                    void perform(async () => {
                                      await simpleForge.cancelPublish(
                                        copy.projectId,
                                      );
                                      notice(
                                        `Canceled publish in ${copy.projectName}.`,
                                      );
                                      await changed();
                                    });
                                  }}
                                >
                                  Cancel interrupted publish
                                </button>
                              </>
                            )}
                            {!leftIndependent &&
                              copy.status !== "current" &&
                              copy.masters.map((master) => (
                                <button
                                  type="button"
                                  className="button button-secondary"
                                  key={master.id}
                                  disabled={busy}
                                  aria-describedby="project-updater-review-description"
                                  onClick={() => showCopy(copy, master)}
                                >
                                  {copy.masters.length > 1
                                    ? `Compare with ${master.name}…`
                                    : "Compare with library copy…"}
                                </button>
                              ))}
                            {copy.canImport && (
                              <button
                                type="button"
                                className="button button-secondary"
                                disabled={busy}
                                aria-describedby="project-updater-review-description"
                                onClick={() =>
                                  void perform(async () => {
                                    setReview(null);
                                    const preview =
                                      await simpleForge.previewImport(
                                        copy.projectId,
                                        kind,
                                        copy.path,
                                      );
                                    setImportName(
                                      copy.masters.length > 0
                                        ? ""
                                        : preview.name,
                                    );
                                    setReview({
                                      type: "import",
                                      copy,
                                      preview,
                                    });
                                  })
                                }
                              >
                                Copy into my library…
                              </button>
                            )}
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
      {masters.size > 0 && (
        <section className="simple-section simple-project-result-group">
          <h3 className="simple-project-group-heading">
            Related copies in your library{" "}
            <span className="simple-project-count">
              {masters.size} {kind}
              {masters.size === 1 ? "" : "s"}
            </span>
          </h3>
          <ul className="simple-project-cards">
            {[...masters.values()].map((master) => (
              <li
                className="simple-panel simple-project-card simple-project-location"
                key={master.id}
              >
                <strong>{master.name}</strong>
                <div className="simple-actions simple-project-row-actions">
                  {eligible(master).length > 0 && (
                    <button
                      type="button"
                      className="button button-secondary"
                      disabled={busy || !writable}
                      aria-describedby="project-updater-review-description"
                      onClick={() => openPublish(master)}
                    >
                      Choose projects to update… ({eligible(master).length})
                    </button>
                  )}
                  <button
                    type="button"
                    className="button button-secondary"
                    disabled={busy}
                    aria-describedby="project-updater-review-description"
                    onClick={() => startAi(master)}
                  >
                    Review library instructions with AI…
                  </button>
                </div>
              </li>
            ))}
          </ul>
        </section>
      )}
    </section>
  );
}
