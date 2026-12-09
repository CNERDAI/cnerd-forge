use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const LOCAL_PROTOCOL_VERSION: u16 = 1;
pub const MAX_LOCAL_REQUEST_BYTES: usize = 1024 * 1024;
pub const MAX_LOCAL_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SandboxLevel {
    ReadOnly,
    WorkspaceWrite,
}

impl SandboxLevel {
    pub fn from_storage(value: &str) -> Result<Self, String> {
        match value {
            "read-only" | "read_only" => Ok(Self::ReadOnly),
            "workspace-write" | "workspace_write" => Ok(Self::WorkspaceWrite),
            _ => Err("Sandbox level must be read-only or workspace-write.".to_string()),
        }
    }

    pub const fn as_storage_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::WorkspaceWrite => "workspace-write",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    Manual,
    AutoSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EscalationPolicy {
    Ask,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectivePermissionPolicy {
    pub requested: SandboxLevel,
    pub machine_ceiling: SandboxLevel,
    pub effective: SandboxLevel,
    pub approval_mode: ApprovalMode,
    pub escalation_policy: EscalationPolicy,
    pub clamp_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MachinePermissionState {
    pub ceiling: SandboxLevel,
    pub blocking_session_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliInstallStatus {
    pub bundled_version: String,
    pub installed_path: Option<String>,
    pub installed_version: Option<String>,
    pub state: String,
    pub path_on_path: bool,
    pub path_guidance: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderCapability {
    Streaming,
    Approvals,
    FileChanges,
    UsageReporting,
    ModelCatalog,
    PerTurnModelOverride,
    SessionResume,
    ContextCompaction,
    SandboxEnforcement,
    WebResearch,
    MultiAgentSupport,
    StructuredHandoffs,
}

impl ProviderCapability {
    pub const ALL: [Self; 12] = [
        Self::Streaming,
        Self::Approvals,
        Self::FileChanges,
        Self::UsageReporting,
        Self::ModelCatalog,
        Self::PerTurnModelOverride,
        Self::SessionResume,
        Self::ContextCompaction,
        Self::SandboxEnforcement,
        Self::WebResearch,
        Self::MultiAgentSupport,
        Self::StructuredHandoffs,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilitySupportLevel {
    Full,
    Limited,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitySupport {
    pub capability: ProviderCapability,
    pub level: CapabilitySupportLevel,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentKind {
    Primary,
    ManagedWorktree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentState {
    Creating,
    Ready,
    Archived,
    Missing,
    Locked,
    Error,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalResolutionSource {
    ManualUi,
    ManualCli,
    AutoSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalCommandId {
    Status,
    AppFocus,
    ProjectList,
    ProjectShow,
    ProjectSelect,
    ProviderList,
    ProviderShow,
    AgentList,
    EnvironmentList,
    EnvironmentShow,
    EnvironmentCreate,
    EnvironmentArchive,
    EnvironmentRemove,
    EnvironmentReconcile,
    PermissionShow,
    PermissionSetCeiling,
    SessionList,
    SessionStart,
    SessionResume,
    SessionSend,
    SessionClose,
    QualityBegin,
    QualityShow,
    QualityCandidate,
    RunShow,
    RunWait,
    RunCancel,
    ApprovalList,
    ApprovalShow,
    ApprovalAllow,
    ApprovalDeny,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalRequest {
    pub protocol_version: u16,
    pub request_id: String,
    pub command: LocalCommandId,
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalResponse {
    pub request_id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<LocalError>,
}

impl LocalResponse {
    pub fn success(request_id: impl Into<String>, result: Value) -> Self {
        Self {
            request_id: request_id.into(),
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(
        request_id: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
        retryable: bool,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            ok: false,
            result: None,
            error: Some(LocalError {
                code: code.into(),
                message: message.into(),
                details: None,
                retryable,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contract_uses_version_one_and_stable_snake_case_commands() {
        let request = LocalRequest {
            protocol_version: LOCAL_PROTOCOL_VERSION,
            request_id: "request-1".to_string(),
            command: LocalCommandId::EnvironmentCreate,
            payload: serde_json::json!({"projectId": "project-1"}),
        };
        let encoded = serde_json::to_value(request).unwrap();
        assert_eq!(encoded["protocolVersion"], 1);
        assert_eq!(encoded["command"], "environment_create");
    }

    #[test]
    fn sandbox_storage_values_remain_backward_compatible() {
        assert_eq!(
            SandboxLevel::from_storage("read-only").unwrap(),
            SandboxLevel::ReadOnly
        );
        assert_eq!(
            SandboxLevel::from_storage("workspace_write").unwrap(),
            SandboxLevel::WorkspaceWrite
        );
    }
}
