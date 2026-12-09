import { useEffect, useRef, useState, type RefObject } from "react";
import type { Project } from "../modules/core/types";
import type { ManagerView } from "../modules/core/workspace-mode";
import {
  whenGuardAllows,
  type NavigationGuard,
} from "../modules/core/navigation-guard";
import { errorMessage } from "../modules/persistence/backend";
import {
  simpleForge,
  type MasterLibrary,
} from "../modules/persistence/forge-simple";
import { SimpleMasterEditor, type MasterItem } from "./SimpleMasterEditor";
import { SimpleProject } from "./SimpleProject";

const viewKinds = {
  agents: "agent",
  library: "skill",
  groups: "team",
} as const;
const viewTitles = {
  agents: "Agents",
  library: "Skills",
  groups: "Teams",
} as const;
const viewIntros = {
  agents:
    "An agent is a reusable assistant with its own instructions. Create it once here, then publish it to any project.",
  library:
    "A skill is packaged know-how in a SKILL.md file that agents can call on when a task needs it.",
  groups:
    "A team bundles agents and skills so a project starts with the right crew and a default lead.",
} as const;

function masterId(item: MasterItem) {
  return item.kind === "skill" ? item.value.masterId : item.value.id;
}

export function SimpleWorkspace({
  view,
  project,
  guard,
  onAddProject,
  onChanged,
}: {
  view: ManagerView;
  project: Project | null;
  guard: RefObject<NavigationGuard<ManagerView> | null>;
  onAddProject: () => void;
  onChanged: () => void;
}) {
  const [library, setLibrary] = useState<MasterLibrary | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  const editorGuard = useRef<NavigationGuard | null>(null);
  const activeView = useRef(view);

  useEffect(() => {
    activeView.current = view;
  }, [view]);

  useEffect(() => {
    const checkNavigation = (next?: ManagerView) =>
      next === activeView.current || (editorGuard.current?.() ?? true);
    guard.current = checkNavigation;
    return () => {
      if (guard.current === checkNavigation) guard.current = null;
    };
  }, [guard]);

  useEffect(() => {
    let current = true;
    void simpleForge
      .listLibrary()
      .then((result) => {
        if (current) setLibrary(result);
      })
      .catch((cause) => {
        if (current) setError(errorMessage(cause));
      });
    return () => {
      current = false;
    };
  }, [reload]);

  async function refreshLibrary() {
    setLibrary(await simpleForge.listLibrary());
  }

  function retryLibrary() {
    setError(null);
    setReload((count) => count + 1);
  }

  if (view === "projects") {
    return (
      <SimpleProject
        key={project?.id ?? "empty"}
        project={project}
        library={library}
        onAdd={onAddProject}
        guard={editorGuard}
        libraryError={error}
        onRetryLibrary={retryLibrary}
        onRefreshLibrary={refreshLibrary}
        onChanged={onChanged}
      />
    );
  }
  return (
    <main className="simple-main simple-masters">
      <header className="simple-masters-header">
        <h1>{viewTitles[view]}</h1>
        <p className="simple-intro">{viewIntros[view]}</p>
      </header>
      {error && (
        <div className="simple-actions">
          <p className="simple-error" role="alert">
            {error}
          </p>
          <button
            className="button button-secondary"
            type="button"
            onClick={retryLibrary}
          >
            Try again
          </button>
        </div>
      )}
      {library ? (
        <MasterList
          key={view}
          view={view}
          library={library}
          editorGuard={editorGuard}
          onReload={async () => {
            onChanged();
            await refreshLibrary();
          }}
        />
      ) : (
        !error && <p role="status">Loading your library…</p>
      )}
    </main>
  );
}

function matches(item: MasterItem, query: string) {
  if (!query) return true;
  return `${item.value.name}\n${item.value.description ?? ""}`
    .toLowerCase()
    .includes(query);
}

function MasterList({
  view,
  library,
  editorGuard,
  onReload,
}: {
  view: Exclude<ManagerView, "projects">;
  library: MasterLibrary;
  editorGuard: RefObject<NavigationGuard | null>;
  onReload: () => Promise<void>;
}) {
  const [selected, setSelected] = useState<string | "new" | null>(null);
  const [editorRevision, setEditorRevision] = useState(0);
  const [notice, setNotice] = useState<string | null>(null);
  const [filter, setFilter] = useState("");
  const kind = viewKinds[view];
  const plural = viewTitles[view].toLowerCase();
  const items: MasterItem[] =
    kind === "agent"
      ? library.agents.map((value) => ({ kind, value }))
      : kind === "skill"
        ? library.skills.map((value) => ({ kind, value }))
        : library.teams.map((value) => ({ kind, value }));
  const selectedItem = items.find((item) => masterId(item) === selected);
  const query = filter.trim().toLowerCase();
  const visible = items.filter((item) => matches(item, query));
  const editing = selected === "new" || Boolean(selectedItem);

  function select(id: string | "new" | null) {
    if (selected === id) return;
    whenGuardAllows(editorGuard.current?.(), () => {
      setNotice(null);
      setSelected(id);
    });
  }

  const toolbar = (
    <div className="simple-list-toolbar">
      <label className="simple-search">
        <span className="sr-only">Filter {plural}</span>
        <input
          type="search"
          placeholder={`Search ${plural}…`}
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
        />
      </label>
      <span className="simple-count" aria-live="polite">
        {query
          ? `${visible.length} of ${items.length} ${plural}`
          : `${items.length} ${items.length === 1 ? kind : plural}`}
      </span>
      <button
        className="button button-primary"
        type="button"
        onClick={() => select("new")}
      >
        New {kind}
      </button>
    </div>
  );

  const empty =
    items.length === 0 ? (
      <div className="simple-empty">
        <p>No {plural} yet.</p>
        <p>Use “New {kind}” to create your first one.</p>
      </div>
    ) : visible.length === 0 ? (
      <div className="simple-empty">
        <p>
          No {plural} match “{filter.trim()}”.
        </p>
        <button
          className="button button-secondary"
          type="button"
          onClick={() => setFilter("")}
        >
          Clear search
        </button>
      </div>
    ) : null;

  return (
    <>
      {notice && (
        <p className="simple-notice" role="status">
          {notice}
        </p>
      )}
      <div className={`simple-library${editing ? " is-editing" : ""}`}>
        <section className="simple-list-pane" aria-label={`Your ${plural}`}>
          {toolbar}
          <div className="simple-scroll simple-list-scroll">
            {empty ?? (
              <ul
                className={editing ? "simple-master-list" : "simple-card-grid"}
              >
                {visible.map((item) => {
                  const id = masterId(item);
                  return (
                    <li key={id}>
                      <button
                        type="button"
                        aria-pressed={selected === id}
                        onClick={() => select(id)}
                      >
                        <strong>{item.value.name}</strong>
                        {item.value.description && (
                          <span>{item.value.description}</span>
                        )}
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        </section>
        {editing && (
          <SimpleMasterEditor
            key={`${selected}:${editorRevision}`}
            kind={kind}
            item={selectedItem ?? null}
            library={library}
            guard={editorGuard}
            onClose={() => select(null)}
            onSaved={async (id, message) => {
              setNotice(message);
              await onReload();
              setSelected(id);
              setEditorRevision((revision) => revision + 1);
            }}
          />
        )}
      </div>
    </>
  );
}
