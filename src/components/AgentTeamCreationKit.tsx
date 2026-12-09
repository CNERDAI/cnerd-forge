import { useState } from "react";
import { Copy, Download, ExternalLink } from "lucide-react";
import instructions from "../../agent-team-kit/AI-INSTRUCTIONS.md?raw";
import template from "../../agent-team-kit/REQUEST-TEMPLATE.md?raw";
import { backend, errorMessage } from "../modules/persistence/backend";
export const TEAM_KIT_URL =
  "https://github.com/CNERDAI/cnerd-forge/tree/main/agent-team-kit";
export function AgentTeamCreationKit({
  requirements,
  onRequirementsChange,
  onImport,
}: {
  requirements: string;
  onRequirementsChange: (value: string) => void;
  onImport: () => void;
}) {
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  async function copy(text: string, label: string) {
    setError("");
    setNotice("");
    try {
      await navigator.clipboard.writeText(text);
      setNotice(`${label} copied.`);
    } catch {
      setError(
        "Could not copy to the clipboard. Select and copy the format instructions below.",
      );
    }
  }
  async function openGuide() {
    setError("");
    setNotice("");
    try {
      await backend.openExternalUrl(TEAM_KIT_URL);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }
  return (
    <section
      className="agent-team-pack-ask-card agent-team-creation-kit"
      aria-label="Create with any AI"
    >
      <h3>Create with any AI</h3>
      <p>
        Use Claude, ChatGPT, Codex, or another assistant to create your team.
      </p>
      <ol>
        <li>Describe the team and copy your request.</li>
        <li>
          Ask your assistant for a verified <code>.cnerd-team.json</code> file.
        </li>
        <li>
          Import and review it, then install. Use Team applies it to a project
          separately.
        </li>
      </ol>
      <label>
        <span>What should this team accomplish?</span>
        <textarea
          rows={5}
          value={requirements}
          onChange={(event) => onRequirementsChange(event.target.value)}
          placeholder="For example: prepare client proposals with a lead, requirements analyst, writer, reviewer, and shared proposal skills."
        />
      </label>
      <div className="agent-team-pack-actions">
        <button
          type="button"
          className="button button-primary"
          disabled={!requirements.trim()}
          onClick={() =>
            void copy(
              template.replace("{{REQUIREMENTS}}", () => requirements.trim()),
              "Request",
            )
          }
        >
          <Copy size={14} /> Copy request
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => void copy(instructions, "Format instructions")}
        >
          <Copy size={14} /> Copy format instructions
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => void openGuide()}
        >
          <ExternalLink size={14} /> Open GitHub guide
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={onImport}
        >
          <Download size={14} /> Choose Team Pack JSON
        </button>
      </div>
      <p className="muted">
        Instructions are available offline. If your assistant cannot open
        GitHub, paste the format instructions too. Hashes and byte counts must
        be calculated with code.
      </p>
      {notice && <p role="status">{notice}</p>}
      {error && (
        <p className="inline-error" role="alert">
          {error}
        </p>
      )}
      <details>
        <summary>Read format instructions</summary>
        <pre className="agent-team-kit-instructions">{instructions}</pre>
      </details>
    </section>
  );
}
