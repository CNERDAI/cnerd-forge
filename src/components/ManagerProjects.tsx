import { FolderOpen, Plus } from "lucide-react";
import type { Project } from "../modules/core/types";

export function ManagerProjects({
  projects,
  selectedProjectId,
  busy,
  onSelect,
  onAdd,
}: {
  projects: Project[];
  selectedProjectId: string | null;
  busy: boolean;
  onSelect: (id: string) => void;
  onAdd: () => void;
}) {
  return (
    <nav
      id="project-sidebar"
      className="manager-projects"
      aria-label="Projects"
      tabIndex={-1}
    >
      <div className="manager-projects-heading">
        <h2>Projects</h2>
        <button
          className="icon-button"
          type="button"
          onClick={onAdd}
          disabled={busy}
          aria-label="Add project"
        >
          <Plus size={17} />
        </button>
      </div>
      {projects.length === 0 ? (
        <p>Choose a project folder to manage its agents, skills, and teams.</p>
      ) : (
        <ul>
          {projects.map((project) => (
            <li key={project.id}>
              <button
                type="button"
                disabled={busy}
                aria-current={
                  selectedProjectId === project.id ? "page" : undefined
                }
                onClick={() => onSelect(project.id)}
                title={project.workspacePath}
              >
                <FolderOpen size={16} aria-hidden="true" />
                <span>{project.name}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </nav>
  );
}
