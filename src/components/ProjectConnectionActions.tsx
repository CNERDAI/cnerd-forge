import { createPortal } from "react-dom";
import type { ConnectionRemovalPreview } from "../modules/core/project-assets";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { LoaderCircle, MoreHorizontal, Trash2, X } from "lucide-react";
import { backend } from "../modules/persistence/backend";
import type { Project } from "../modules/core/types";

export function ProjectConnectionActions({
  projectId,
  kind,
  id,
  name,
  disabled,
  onRemoved,
  remainingSources = [],
  children,
}: {
  projectId: string;
  kind: "team" | "agent" | "skill";
  id: string;
  name: string;
  disabled: boolean;
  onRemoved: (project: Project) => void;
  remainingSources?: string[];
  children: ReactNode;
}) {
  const [menu, setMenu] = useState(false);
  const [menuPosition, setMenuPosition] = useState({ left: 0, top: 0 });
  const menuHost = useRef<HTMLDivElement>(null);
  const [preview, setPreview] = useState<ConnectionRemovalPreview | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [reviewing, setReviewing] = useState(false);
  const host = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const owner = useRef(projectId);
  owner.current = projectId;
  useEffect(() => {
    if (!menu) return;
    function close(event: PointerEvent) {
      if (
        !host.current?.contains(event.target as Node) &&
        !menuHost.current?.contains(event.target as Node)
      )
        setMenu(false);
    }
    document.addEventListener("pointerdown", close);
    return () => document.removeEventListener("pointerdown", close);
  }, [menu]);
  useEffect(() => {
    if (reviewing) dialog.current?.showModal();
  }, [reviewing]);
  function openMenu() {
    if (disabled || busy || reviewing) return;
    const rect = trigger.current?.getBoundingClientRect();
    if (rect)
      setMenuPosition({
        left: Math.max(8, Math.min(rect.right - 260, window.innerWidth - 268)),
        top: Math.max(8, Math.min(rect.bottom + 4, window.innerHeight - 64)),
      });
    setMenu(true);
  }
  function close() {
    if (busy) return;
    setReviewing(false);
    setPreview(null);
    setError(null);
    trigger.current?.focus();
  }
  async function review(
    includeExistingAgentFiles = preview?.includeExistingAgentFiles ?? false,
  ) {
    setMenu(false);
    setReviewing(true);
    setBusy(true);
    setError(null);
    try {
      const result = await backend.previewProjectConnectionRemoval(
        projectId,
        kind,
        id,
        name,
        includeExistingAgentFiles,
      );
      if (owner.current === projectId) setPreview(result);
    } catch (error) {
      if (owner.current === projectId) setError(String(error));
    } finally {
      if (owner.current === projectId) setBusy(false);
    }
  }
  async function remove() {
    if (!preview || busy) return;
    setBusy(true);
    setError(null);
    try {
      const project = await backend.removeProjectConnection(
        projectId,
        kind,
        id,
        name,
        preview.fingerprint,
        preview.includeExistingAgentFiles,
      );
      if (owner.current !== projectId) return;
      setReviewing(false);
      setPreview(null);
      onRemoved(project);
    } catch (error) {
      if (owner.current === projectId) setError(String(error));
    } finally {
      if (owner.current === projectId) setBusy(false);
    }
  }
  return (
    <div
      ref={host}
      className="project-connection-row"
      onContextMenu={(event) => {
        event.preventDefault();
        if (!disabled) openMenu();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape" && menu) {
          event.stopPropagation();
          setMenu(false);
          trigger.current?.focus();
        }
        if (
          (event.key === "ContextMenu" ||
            (event.shiftKey && event.key === "F10")) &&
          !disabled
        ) {
          event.preventDefault();
          openMenu();
        }
      }}
    >
      {children}
      <button
        ref={trigger}
        type="button"
        className="project-connection-actions"
        aria-label={`Actions for ${name}`}
        aria-haspopup="menu"
        aria-expanded={menu}
        disabled={disabled || busy}
        onClick={() => (menu ? setMenu(false) : openMenu())}
      >
        <MoreHorizontal size={16} />
      </button>
      {menu &&
        createPortal(
          <div
            ref={menuHost}
            style={menuPosition}
            className="project-connection-menu"
            role="menu"
            aria-label={`${name} actions`}
          >
            <button
              type="button"
              role="menuitem"
              autoFocus
              onClick={() => void review()}
            >
              <Trash2 size={14} />{" "}
              {kind === "team"
                ? "Remove team from project…"
                : "Remove from project…"}
            </button>
          </div>,
          document.body,
        )}
      {reviewing && (
        <dialog
          ref={dialog}
          className="project-connection-dialog"
          aria-labelledby={`removal-title-${id}`}
          onCancel={(event) => {
            event.preventDefault();
            close();
          }}
          onKeyDown={(event) => event.stopPropagation()}
        >
          <header>
            <h3 id={`removal-title-${id}`}>Remove {name} from project?</h3>
            <button
              type="button"
              className="icon-button"
              aria-label="Close removal preview"
              disabled={busy}
              onClick={close}
            >
              <X size={18} />
            </button>
          </header>
          <div className="project-connection-review">
            {busy && !preview && (
              <p role="status">
                <LoaderCircle size={16} className="is-spinning" /> Checking
                project connections…
              </p>
            )}
            {error && (
              <p role="alert" className="project-connection-error">
                {error}
              </p>
            )}
            {preview && (
              <>
                {preview.blockers.map((message) => (
                  <p
                    role="alert"
                    className="project-connection-error"
                    key={message}
                  >
                    {message}
                  </p>
                ))}
                {preview.optionalAgentFiles.length > 0 && (
                  <div className="project-connection-existing-files">
                    <label>
                      <input
                        type="checkbox"
                        checked={preview.includeExistingAgentFiles}
                        disabled={busy}
                        onChange={(event) => void review(event.target.checked)}
                      />{" "}
                      Include existing associated agent files
                    </label>
                    <p>
                      These files were already present or have no recorded team
                      ownership. Include them to remove their portable agents
                      too.
                    </p>
                    <ul>
                      {preview.optionalAgentFiles.map((file) => (
                        <li key={file}>
                          <code>{file}</code>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                <h4>Connections to remove</h4>
                <ul>
                  {preview.connections.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
                {preview.files.length > 0 && (
                  <>
                    <h4>Project files to remove</h4>
                    <ul>
                      {preview.files.map((file) => (
                        <li key={file}>
                          <code>{file}</code>
                        </li>
                      ))}
                    </ul>
                    <p>
                      A recoverable backup will be saved in this project’s{" "}
                      <code>.cnerd/removed-connections</code> folder.
                    </p>
                  </>
                )}
                {preview.filesToAdd.length > 0 && (
                  <>
                    <h4>Project copies to keep available</h4>
                    <ul>
                      {preview.filesToAdd.map((file) => (
                        <li key={file}>
                          <code>{file}</code>
                        </li>
                      ))}
                    </ul>
                  </>
                )}
                {remainingSources.length > 0 && (
                  <>
                    <h4>Other enabled sources</h4>
                    <p>
                      These sources can keep this skill available after its
                      project connection is removed.
                    </p>
                    <ul>
                      {remainingSources.map((source) => (
                        <li key={source}>{source}</li>
                      ))}
                    </ul>
                  </>
                )}
                <h4>Kept</h4>
                <ul>
                  {preview.preserved.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </>
            )}
          </div>
          <footer>
            <button
              type="button"
              className="button button-secondary"
              disabled={busy}
              onClick={close}
            >
              Cancel
            </button>
            {error && (
              <button
                type="button"
                className="button button-secondary"
                disabled={busy}
                onClick={() => void review()}
              >
                Refresh preview
              </button>
            )}
            <button
              type="button"
              className="button button-danger"
              disabled={
                busy ||
                !preview ||
                preview.blockers.length > 0 ||
                Boolean(error)
              }
              onClick={() => void remove()}
            >
              {busy ? (
                <LoaderCircle size={14} className="is-spinning" />
              ) : (
                <Trash2 size={14} />
              )}{" "}
              Remove from project
            </button>
          </footer>
        </dialog>
      )}
    </div>
  );
}
