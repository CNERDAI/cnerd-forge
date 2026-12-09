import {
  createContext,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";

export function DefinitionQuality({
  projectId,
  path,
  configuration,
  revision,
}: {
  projectId: string;
  path: string;
  configuration: string;
  revision: number;
}) {
  const [status, setStatus] = useState("Checking qualification");
  useEffect(() => {
    let disposed = false;
    setStatus("Checking qualification");
    void invoke<string>("quality_definition_status", {
      projectId,
      path,
      configuration,
    })
      .then((value) => {
        if (!disposed) setStatus(value);
      })
      .catch(() => {
        if (!disposed)
          setStatus("Qualification unavailable — supervised trial only");
      });
    return () => {
      disposed = true;
    };
  }, [projectId, path, configuration, revision]);
  return (
    <details className="definition-quality">
      <summary>Qualification: {status}</summary>
      <p>
        Behavioral qualification is specific to the saved definition, policy,
        evaluation suite, and tested execution configuration. Edits and model
        changes require fresh evaluation. Drafts are available for supervised
        trials.
      </p>
      <p>
        Definition: <code>{path}</code>
      </p>
      <p>
        Execution configuration: <code>{configuration}</code>
      </p>
    </details>
  );
}

const QualityScope = createContext<{
  projectId: string;
  workspacePath: string;
  configuration: string;
} | null>(null);
export function DefinitionQualityScope({
  projectId,
  workspacePath,
  configuration,
  children,
}: {
  projectId: string;
  workspacePath: string;
  configuration: string;
  children: ReactNode;
}) {
  return (
    <QualityScope.Provider value={{ projectId, workspacePath, configuration }}>
      {children}
    </QualityScope.Provider>
  );
}
export function ProjectDefinitionQuality({
  path,
  name,
  revision,
}: {
  path: string;
  name: string;
  revision: string;
}) {
  const scope = useContext(QualityScope);
  if (!scope) return <p>Quality not assessed — supervised trials only.</p>;
  const prefix = scope.workspacePath.replace(/\/$/, "") + "/";
  const identity = path.startsWith(prefix)
    ? path.slice(prefix.length)
    : `skill:${name}`;
  return (
    <DefinitionQuality
      key={revision}
      projectId={scope.projectId}
      path={
        identity.endsWith("SKILL.md") || identity.startsWith("skill:")
          ? identity
          : `${identity}/SKILL.md`
      }
      configuration={scope.configuration}
      revision={0}
    />
  );
}
