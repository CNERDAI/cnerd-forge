import { LoaderCircle, RefreshCw } from "lucide-react";
import type {
  AgentExecutionTarget,
  ProviderConnection,
  RuntimeModel,
  RuntimeProvider,
} from "../modules/core/types";

function modelCatalogKey(providerId: string, connectionId: string) {
  return `${providerId}:${connectionId}`;
}

function providerLabel(providerId: string) {
  if (providerId === "anthropic") return "Claude";
  if (providerId === "openai-compatible") return "OpenAI-compatible";
  return "OpenAI / Codex";
}

function defaultConnectionId(providerId: string) {
  if (providerId === "anthropic") return "claude-cli";
  if (providerId === "openai-compatible") {
    return "openai-compatible-endpoint";
  }
  return "codex-cli";
}

interface ExecutionTargetFieldsProps {
  target: AgentExecutionTarget | null;
  onChange: (target: AgentExecutionTarget | null) => void;
  providers?: RuntimeProvider[];
  connections: ProviderConnection[];
  modelsByTarget: Record<string, RuntimeModel[]>;
  modelCatalogErrors?: Record<string, string | null>;
  modelCatalogLoading?: Record<string, boolean>;
  onRetryModels?: (providerId: string, connectionId: string) => void;
  compact?: boolean;
  providerRequired?: boolean;
}

export function ExecutionTargetFields({
  target,
  onChange,
  providers = [],
  connections,
  modelsByTarget,
  modelCatalogErrors = {},
  modelCatalogLoading = {},
  onRetryModels,
  compact = false,
  providerRequired = false,
}: ExecutionTargetFieldsProps) {
  const selectableProviders = providers.filter(
    (provider) => provider.availability === "available",
  );
  const providerOptions =
    selectableProviders.length > 0
      ? selectableProviders
      : (Array.from(
          new Set(connections.map((connection) => connection.providerId)),
        ).length > 0
          ? Array.from(
              new Set(connections.map((connection) => connection.providerId)),
            )
          : ["codex", "anthropic"]
        ).map((providerId) => ({
          id: providerId,
          name: providerLabel(providerId),
        }));
  const providerConnections = target
    ? connections.filter(
        (connection) => connection.providerId === target.providerId,
      )
    : [];
  const catalogKey = target
    ? modelCatalogKey(target.providerId, target.connectionId)
    : "";
  const models = target
    ? (modelsByTarget[catalogKey] ?? modelsByTarget[target.providerId] ?? [])
    : [];
  const catalogError = catalogKey ? modelCatalogErrors[catalogKey] : null;
  const loading = catalogKey ? modelCatalogLoading[catalogKey] : false;
  const selectedModel = target?.modelId
    ? models.find((model) => model.id === target.modelId)
    : null;
  const reasoningOptions = selectedModel?.supportedEfforts ?? [];

  function updateProvider(providerId: string) {
    if (!providerId) {
      onChange(null);
      return;
    }
    const connection =
      connections.find(
        (candidate) =>
          candidate.providerId === providerId && candidate.isDefault,
      ) ?? connections.find((candidate) => candidate.providerId === providerId);
    onChange({
      providerId,
      connectionId: connection?.id ?? defaultConnectionId(providerId),
      modelPolicy: "auto",
      modelId: null,
      reasoningEffort: null,
    });
  }

  return (
    <div className="execution-target-fields">
      <label>
        <span>Provider{providerRequired ? " *" : ""}</span>
        <select
          value={target?.providerId ?? ""}
          required={providerRequired}
          aria-invalid={providerRequired && !target ? "true" : undefined}
          onChange={(event) => updateProvider(event.currentTarget.value)}
        >
          <option value="">Select a provider</option>
          {providerOptions.map((provider) => (
            <option key={provider.id} value={provider.id}>
              {provider.name}
            </option>
          ))}
        </select>
      </label>
      {target && !compact && (
        <label>
          <span>Connection</span>
          <select
            value={target.connectionId}
            onChange={(event) =>
              onChange({
                ...target,
                connectionId: event.currentTarget.value,
                modelPolicy: "auto",
                modelId: null,
                reasoningEffort: null,
              })
            }
          >
            {providerConnections.length === 0 && (
              <option value={target.connectionId}>{target.connectionId}</option>
            )}
            {providerConnections.map((connection) => (
              <option
                key={connection.id}
                value={connection.id}
                disabled={!connection.available}
              >
                {connection.name}
                {connection.authenticated ? " · ready" : " · setup required"}
              </option>
            ))}
          </select>
        </label>
      )}
      {target && (
        <label>
          <span>Model</span>
          <select
            value={
              target.modelPolicy === "auto"
                ? "auto"
                : (target.modelId ?? "auto")
            }
            onChange={(event) => {
              const modelId = event.currentTarget.value;
              onChange(
                modelId === "auto"
                  ? {
                      ...target,
                      modelPolicy: "auto",
                      modelId: null,
                      reasoningEffort: null,
                    }
                  : {
                      ...target,
                      modelPolicy: "pinned",
                      modelId,
                      reasoningEffort: null,
                    },
              );
            }}
          >
            <option value="auto">Auto</option>
            {models.map((model) => (
              <option key={model.id} value={model.id}>
                {model.displayName}
              </option>
            ))}
          </select>
        </label>
      )}
      {target && !compact && (
        <label>
          <span>Reasoning</span>
          <select
            value={target.reasoningEffort ?? "auto"}
            onChange={(event) =>
              onChange({
                ...target,
                reasoningEffort:
                  event.currentTarget.value === "auto"
                    ? null
                    : event.currentTarget.value,
              })
            }
          >
            <option value="auto">Auto</option>
            {reasoningOptions.map((effort) => (
              <option key={effort} value={effort}>
                {effort === "xhigh"
                  ? "Extra high"
                  : `${effort.charAt(0).toUpperCase()}${effort.slice(1)}`}
              </option>
            ))}
          </select>
        </label>
      )}
      {target && (loading || catalogError || models.length === 0) && (
        <div className="execution-target-catalog-status" role="status">
          {loading ? (
            <>
              <LoaderCircle className="is-spinning" size={13} /> Loading models…
            </>
          ) : catalogError ? (
            <>
              <span>Models could not load. Auto is still available.</span>
              {onRetryModels && (
                <button
                  type="button"
                  onClick={() =>
                    onRetryModels(target.providerId, target.connectionId)
                  }
                >
                  <RefreshCw size={12} /> Retry
                </button>
              )}
            </>
          ) : (
            <span>No named models were reported. Auto is still available.</span>
          )}
        </div>
      )}
    </div>
  );
}
