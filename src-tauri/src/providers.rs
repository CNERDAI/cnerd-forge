use crate::{
    application_contract::{
        CapabilitySupport, CapabilitySupportLevel, ProviderCapability, SandboxLevel,
    },
    core::{AgentExecutionTarget, RuntimeProvider},
};

pub const CODEX_PROVIDER_ID: &str = "codex";
pub const ANTHROPIC_PROVIDER_ID: &str = "anthropic";
pub const OPENAI_COMPATIBLE_PROVIDER_ID: &str = "openai-compatible";
pub const CODEX_CLI_CONNECTION_ID: &str = "codex-cli";
pub const CLAUDE_CLI_CONNECTION_ID: &str = "claude-cli";
pub const ANTHROPIC_PLATFORM_CONNECTION_ID: &str = "anthropic-platform";
pub const OPENAI_COMPATIBLE_CONNECTION_ID: &str = "openai-compatible-endpoint";

pub fn default_execution_target(provider_id: &str) -> Result<AgentExecutionTarget, String> {
    let connection_id = match provider_id {
        CODEX_PROVIDER_ID => CODEX_CLI_CONNECTION_ID,
        ANTHROPIC_PROVIDER_ID => CLAUDE_CLI_CONNECTION_ID,
        OPENAI_COMPATIBLE_PROVIDER_ID => OPENAI_COMPATIBLE_CONNECTION_ID,
        _ => return Err(format!("Unknown runtime provider: {provider_id}.")),
    };
    Ok(AgentExecutionTarget {
        provider_id: provider_id.to_string(),
        connection_id: connection_id.to_string(),
        model_policy: "auto".to_string(),
        model_id: None,
        reasoning_effort: None,
    })
}

pub fn catalog() -> Vec<RuntimeProvider> {
    vec![
        RuntimeProvider {
            id: CODEX_PROVIDER_ID.to_string(),
            name: "OpenAI / Codex".to_string(),
            description: "Supported Codex App Server adapter for local development sessions."
                .to_string(),
            availability: "available".to_string(),
            runtime_kind: "local_process".to_string(),
            setup_summary: "Uses the installed Codex CLI and its supported authentication."
                .to_string(),
            capabilities: capability_matrix(&[
                (ProviderCapability::Streaming, CapabilitySupportLevel::Full, None),
                (ProviderCapability::Approvals, CapabilitySupportLevel::Full, None),
                (ProviderCapability::FileChanges, CapabilitySupportLevel::Full, None),
                (ProviderCapability::UsageReporting, CapabilitySupportLevel::Full, None),
                (ProviderCapability::ModelCatalog, CapabilitySupportLevel::Full, None),
                (ProviderCapability::PerTurnModelOverride, CapabilitySupportLevel::Full, None),
                (ProviderCapability::SessionResume, CapabilitySupportLevel::Full, None),
                (ProviderCapability::ContextCompaction, CapabilitySupportLevel::Full, None),
                (ProviderCapability::SandboxEnforcement, CapabilitySupportLevel::Full, None),
                (ProviderCapability::WebResearch, CapabilitySupportLevel::Full, Some("Live provider-hosted search is available as an explicit per-run opt-in.")),
                (ProviderCapability::MultiAgentSupport, CapabilitySupportLevel::Limited, Some("Available only through bounded Team Runs with an explicit lead boundary.")),
                (ProviderCapability::StructuredHandoffs, CapabilitySupportLevel::Full, None),
            ]),
            recommended: true,
            unavailable_reason: None,
        },
        RuntimeProvider {
            id: ANTHROPIC_PROVIDER_ID.to_string(),
            name: "Anthropic / Claude".to_string(),
            description: "Claude Code CLI adapter with local-login and Platform-key connections."
                .to_string(),
            availability: "available".to_string(),
            runtime_kind: "local_process".to_string(),
            setup_summary:
                "Uses the installed Claude CLI by default; Anthropic Platform keys stay in the OS credential store."
                    .to_string(),
            capabilities: capability_matrix(&[
                (ProviderCapability::Streaming, CapabilitySupportLevel::Full, None),
                (ProviderCapability::Approvals, CapabilitySupportLevel::Unsupported, Some("Claude sessions do not expose CNERD's interactive approval protocol.")),
                (ProviderCapability::FileChanges, CapabilitySupportLevel::Limited, Some("File changes are observed from the local CLI rather than native structured approval events.")),
                (ProviderCapability::UsageReporting, CapabilitySupportLevel::Limited, Some("Usage detail depends on the selected Claude connection.")),
                (ProviderCapability::ModelCatalog, CapabilitySupportLevel::Full, None),
                (ProviderCapability::PerTurnModelOverride, CapabilitySupportLevel::Unsupported, Some("The selected model is fixed for the resumed Claude session.")),
                (ProviderCapability::SessionResume, CapabilitySupportLevel::Full, None),
                (ProviderCapability::ContextCompaction, CapabilitySupportLevel::Unsupported, Some("CNERD cannot request native Claude context compaction.")),
                (ProviderCapability::SandboxEnforcement, CapabilitySupportLevel::Limited, Some("CNERD enforces Claude sessions in read-only plan mode; workspace-write sessions are not available.")),
                (ProviderCapability::WebResearch, CapabilitySupportLevel::Full, Some("Claude WebSearch and WebFetch are available as an explicit per-run opt-in.")),
                (ProviderCapability::MultiAgentSupport, CapabilitySupportLevel::Limited, Some("Claude may participate only in bounded read-only collaboration phases.")),
                (ProviderCapability::StructuredHandoffs, CapabilitySupportLevel::Full, None),
            ]),
            recommended: false,
            unavailable_reason: None,
        },
        planned_provider(
            "gemini",
            "Gemini",
            "Planned remote API adapter.",
            "The Gemini adapter has not been implemented in this build.",
        ),
        planned_provider(
            "xai",
            "xAI",
            "Planned remote API adapter.",
            "The xAI adapter has not been implemented in this build.",
        ),
        planned_provider(
            "openrouter",
            "OpenRouter",
            "Planned remote routing adapter.",
            "The OpenRouter adapter has not been implemented in this build.",
        ),
        RuntimeProvider {
            id: OPENAI_COMPATIBLE_PROVIDER_ID.to_string(),
            name: "OpenAI-compatible endpoint".to_string(),
            description: "User-configured local or LAN model server with an OpenAI-compatible API."
                .to_string(),
            availability: "available".to_string(),
            runtime_kind: "configurable_endpoint".to_string(),
            setup_summary:
                "Uses a tested base URL without credentials; sessions are forced read-only."
                    .to_string(),
            capabilities: capability_matrix(&[
                (ProviderCapability::Streaming, CapabilitySupportLevel::Full, None),
                (ProviderCapability::Approvals, CapabilitySupportLevel::Unsupported, Some("This connection does not expose CNerd Forge approval requests.")),
                (ProviderCapability::FileChanges, CapabilitySupportLevel::Unsupported, Some("The local-model adapter never exposes file or shell tools.")),
                (ProviderCapability::UsageReporting, CapabilitySupportLevel::Limited, Some("Token counts are recorded when the compatible server includes streaming usage.")),
                (ProviderCapability::ModelCatalog, CapabilitySupportLevel::Full, None),
                (ProviderCapability::PerTurnModelOverride, CapabilitySupportLevel::Full, None),
                (ProviderCapability::SessionResume, CapabilitySupportLevel::Limited, Some("CNerd Forge reconstructs bounded chat history because the endpoint is stateless.")),
                (ProviderCapability::ContextCompaction, CapabilitySupportLevel::Unsupported, Some("Native context compaction is not available for compatible endpoints.")),
                (ProviderCapability::SandboxEnforcement, CapabilitySupportLevel::Limited, Some("CNerd Forge forces these sessions to read-only and supplies no execution tools.")),
                (ProviderCapability::WebResearch, CapabilitySupportLevel::Unsupported, Some("Provider-hosted web research is disabled for local-model sessions.")),
                (ProviderCapability::MultiAgentSupport, CapabilitySupportLevel::Unsupported, Some("Local-model sessions are single-agent in this release.")),
                (ProviderCapability::StructuredHandoffs, CapabilitySupportLevel::Unsupported, Some("Structured handoffs are not implemented for compatible endpoints.")),
            ]),
            recommended: false,
            unavailable_reason: None,
        },
    ]
}

pub fn find(provider_id: &str) -> Option<RuntimeProvider> {
    catalog()
        .into_iter()
        .find(|provider| provider.id == provider_id)
}

pub fn require_available(provider_id: &str) -> Result<RuntimeProvider, String> {
    #[cfg(feature = "native-qa")]
    if provider_id != CODEX_PROVIDER_ID {
        return Err("Native QA permits only its network-free scripted provider.".into());
    }
    let provider =
        find(provider_id).ok_or_else(|| format!("Unknown runtime provider: {provider_id}."))?;
    if provider.availability != "available" {
        return Err(provider
            .unavailable_reason
            .clone()
            .unwrap_or_else(|| format!("{} is not available in this build.", provider.name)));
    }
    Ok(provider)
}

pub fn validate_execution_target(target: &AgentExecutionTarget) -> Result<(), String> {
    require_available(&target.provider_id)?;
    let valid_connection = match target.provider_id.as_str() {
        CODEX_PROVIDER_ID => target.connection_id == CODEX_CLI_CONNECTION_ID,
        ANTHROPIC_PROVIDER_ID => matches!(
            target.connection_id.as_str(),
            CLAUDE_CLI_CONNECTION_ID | ANTHROPIC_PLATFORM_CONNECTION_ID
        ),
        OPENAI_COMPATIBLE_PROVIDER_ID => {
            target.connection_id == OPENAI_COMPATIBLE_CONNECTION_ID
                || target.connection_id.starts_with("openai-compatible-")
        }
        _ => false,
    };
    if !valid_connection {
        return Err("The selected connection does not belong to that provider.".to_string());
    }
    if !matches!(target.model_policy.as_str(), "auto" | "pinned") {
        return Err("Model policy must be auto or pinned.".to_string());
    }
    if target.model_policy == "pinned"
        && target
            .model_id
            .as_deref()
            .is_none_or(|model| model.trim().is_empty())
    {
        return Err("Choose a model before pinning an execution target.".to_string());
    }
    if target
        .model_id
        .as_deref()
        .is_some_and(|model| model.chars().count() > 120)
    {
        return Err("Model identifiers must be 120 characters or fewer.".to_string());
    }
    Ok(())
}

pub fn validate_sandbox(provider_id: &str, sandbox: SandboxLevel) -> Result<(), String> {
    let provider = require_available(provider_id)?;
    require_capability(&provider, ProviderCapability::SandboxEnforcement)?;
    if provider_id == ANTHROPIC_PROVIDER_ID && sandbox == SandboxLevel::WorkspaceWrite {
        return Err(
            "Claude workspace-write sessions are unavailable because its CNERD adapter enforces read-only plan mode."
                .to_string(),
        );
    }
    if provider_id == OPENAI_COMPATIBLE_PROVIDER_ID && sandbox == SandboxLevel::WorkspaceWrite {
        return Err(
            "OpenAI-compatible sessions are read-only because this adapter exposes no execution tools."
                .to_string(),
        );
    }
    Ok(())
}

pub fn require_capability(
    provider: &RuntimeProvider,
    capability: ProviderCapability,
) -> Result<&CapabilitySupport, String> {
    let support = provider
        .capabilities
        .iter()
        .find(|entry| entry.capability == capability)
        .ok_or_else(|| {
            format!(
                "{} did not report a complete capability matrix.",
                provider.name
            )
        })?;
    if support.level == CapabilitySupportLevel::Unsupported {
        return Err(support
            .reason
            .clone()
            .unwrap_or_else(|| format!("{} does not support this operation.", provider.name)));
    }
    Ok(support)
}

fn capability_matrix(
    overrides: &[(ProviderCapability, CapabilitySupportLevel, Option<&str>)],
) -> Vec<CapabilitySupport> {
    ProviderCapability::ALL
        .into_iter()
        .map(|capability| {
            let (level, reason) = overrides
                .iter()
                .find(|entry| entry.0 == capability)
                .map(|entry| (entry.1, entry.2.map(str::to_string)))
                .unwrap_or((
                    CapabilitySupportLevel::Unsupported,
                    Some("This capability has not been verified for the provider.".to_string()),
                ));
            CapabilitySupport {
                capability,
                level,
                reason,
            }
        })
        .collect()
}

fn unsupported_matrix(reason: &str) -> Vec<CapabilitySupport> {
    ProviderCapability::ALL
        .into_iter()
        .map(|capability| CapabilitySupport {
            capability,
            level: CapabilitySupportLevel::Unsupported,
            reason: Some(reason.to_string()),
        })
        .collect()
}

fn planned_provider(
    id: &str,
    name: &str,
    description: &str,
    unavailable_reason: &str,
) -> RuntimeProvider {
    RuntimeProvider {
        id: id.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        availability: "planned".to_string(),
        runtime_kind: "remote_api".to_string(),
        setup_summary: "Credentials and network settings are not collected in this build."
            .to_string(),
        capabilities: unsupported_matrix(unavailable_reason),
        recommended: false,
        unavailable_reason: Some(unavailable_reason.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalog_has_unique_ids_and_available_recommended_runtime() {
        let providers = catalog();
        let ids = providers
            .iter()
            .map(|provider| provider.id.as_str())
            .collect::<HashSet<_>>();
        assert_eq!(ids.len(), providers.len());

        let available = providers
            .iter()
            .filter(|provider| provider.availability == "available")
            .collect::<Vec<_>>();
        assert_eq!(available.len(), 3);
        assert!(
            available
                .iter()
                .any(|provider| provider.id == CODEX_PROVIDER_ID)
        );
        assert!(
            available
                .iter()
                .any(|provider| provider.id == ANTHROPIC_PROVIDER_ID)
        );
        assert!(
            available
                .iter()
                .any(|provider| provider.id == OPENAI_COMPATIBLE_PROVIDER_ID)
        );
        assert!(available.iter().any(|provider| provider.recommended));
        assert!(providers.iter().all(|provider| {
            provider.capabilities.len() == ProviderCapability::ALL.len()
                && ProviderCapability::ALL.iter().all(|capability| {
                    provider
                        .capabilities
                        .iter()
                        .any(|entry| &entry.capability == capability)
                })
        }));
    }

    #[test]
    fn unavailable_and_unknown_runtimes_are_rejected() {
        assert!(require_available("codex").is_ok());
        assert!(require_available("anthropic").is_ok());
        assert!(require_available("openai-compatible").is_ok());
        assert_eq!(
            require_available("missing").unwrap_err(),
            "Unknown runtime provider: missing."
        );
    }

    #[test]
    fn compatible_connections_accept_stable_generated_ids() {
        let mut target = default_execution_target(OPENAI_COMPATIBLE_PROVIDER_ID).unwrap();
        target.connection_id = "openai-compatible-gx10-quinn".to_string();
        assert!(validate_execution_target(&target).is_ok());
        target.connection_id = "unrelated-connection".to_string();
        assert!(validate_execution_target(&target).is_err());
    }

    #[test]
    fn unsupported_capabilities_are_rejected_before_launch() {
        let codex = require_available(CODEX_PROVIDER_ID).unwrap();
        let claude = require_available(ANTHROPIC_PROVIDER_ID).unwrap();
        assert_eq!(
            codex
                .capabilities
                .iter()
                .find(|entry| entry.capability == ProviderCapability::SandboxEnforcement)
                .unwrap()
                .level,
            CapabilitySupportLevel::Full
        );
        let claude_sandbox = claude
            .capabilities
            .iter()
            .find(|entry| entry.capability == ProviderCapability::SandboxEnforcement)
            .unwrap();
        assert_eq!(claude_sandbox.level, CapabilitySupportLevel::Limited);
        assert!(claude_sandbox.reason.is_some());
        assert!(require_capability(&claude, ProviderCapability::Approvals).is_err());
        assert!(require_capability(&claude, ProviderCapability::Streaming).is_ok());
        assert!(validate_sandbox(ANTHROPIC_PROVIDER_ID, SandboxLevel::ReadOnly).is_ok());
        assert!(validate_sandbox(ANTHROPIC_PROVIDER_ID, SandboxLevel::WorkspaceWrite).is_err());
        assert!(validate_sandbox(OPENAI_COMPATIBLE_PROVIDER_ID, SandboxLevel::ReadOnly).is_ok());
        assert!(
            validate_sandbox(OPENAI_COMPATIBLE_PROVIDER_ID, SandboxLevel::WorkspaceWrite).is_err()
        );
    }
}
