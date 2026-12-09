use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct UsageSnapshot {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub cached_tokens: Option<i64>,
    pub cache_write_tokens: Option<i64>,
    pub reasoning_output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub context_tokens: Option<i64>,
    pub metadata: Value,
}

pub fn usage_snapshot(message: &Value) -> Option<UsageSnapshot> {
    if message.get("method").and_then(Value::as_str) == Some("thread/tokenUsage/updated") {
        let params = message.get("params")?;
        let usage = params.get("tokenUsage")?;
        let last = usage.get("last")?;
        let input_tokens = last.get("inputTokens").and_then(Value::as_i64);
        let output_tokens = last.get("outputTokens").and_then(Value::as_i64);
        return Some(UsageSnapshot {
            input_tokens,
            output_tokens,
            cached_tokens: last.get("cachedInputTokens").and_then(Value::as_i64),
            cache_write_tokens: last.get("cacheWriteInputTokens").and_then(Value::as_i64),
            reasoning_output_tokens: last.get("reasoningOutputTokens").and_then(Value::as_i64),
            total_tokens: last
                .get("totalTokens")
                .and_then(Value::as_i64)
                .or_else(|| Some(input_tokens?.saturating_add(output_tokens?))),
            context_tokens: usage.get("modelContextWindow").and_then(Value::as_i64),
            metadata: usage.clone(),
        });
    }

    if message.get("type").and_then(Value::as_str) == Some("openai_compatible_usage") {
        let usage = message.get("usage")?;
        let input_tokens = usage.get("prompt_tokens").and_then(Value::as_i64);
        let output_tokens = usage.get("completion_tokens").and_then(Value::as_i64);
        return Some(UsageSnapshot {
            input_tokens,
            output_tokens,
            total_tokens: usage
                .get("total_tokens")
                .and_then(Value::as_i64)
                .or_else(|| Some(input_tokens?.saturating_add(output_tokens?))),
            metadata: usage.clone(),
            ..UsageSnapshot::default()
        });
    }

    if message.get("type").and_then(Value::as_str) != Some("result") {
        return None;
    }
    let usage = message.get("usage")?;
    let base_input = usage
        .get("input_tokens")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let cached_tokens = usage
        .get("cache_read_input_tokens")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let cache_write_tokens = usage
        .get("cache_creation_input_tokens")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let output_tokens = usage
        .get("output_tokens")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let input_tokens = base_input
        .saturating_add(cached_tokens)
        .saturating_add(cache_write_tokens);
    Some(UsageSnapshot {
        input_tokens: Some(input_tokens),
        output_tokens: Some(output_tokens),
        cached_tokens: Some(cached_tokens),
        cache_write_tokens: Some(cache_write_tokens),
        reasoning_output_tokens: None,
        total_tokens: Some(input_tokens.saturating_add(output_tokens)),
        context_tokens: message.get("model_context_window").and_then(Value::as_i64),
        metadata: usage.clone(),
    })
}

pub fn provider_model(message: &Value) -> Option<&str> {
    if message.get("type").and_then(Value::as_str) == Some("openai_compatible_init") {
        return message.get("model").and_then(Value::as_str);
    }
    if message.get("type").and_then(Value::as_str) != Some("system")
        || message.get("subtype").and_then(Value::as_str) != Some("init")
    {
        return None;
    }
    message.get("model").and_then(Value::as_str)
}

pub fn starts_tool(message: &Value) -> bool {
    if message.get("method").and_then(Value::as_str) != Some("item/started") {
        return false;
    }

    matches!(
        message.pointer("/params/item/type").and_then(Value::as_str),
        Some("commandExecution" | "fileChange" | "mcpToolCall" | "dynamicToolCall")
    )
}

pub fn completed_run_state(message: &Value) -> Option<(&'static str, Option<String>)> {
    if message.get("method")?.as_str()? != "turn/completed" {
        return None;
    }

    let status = message.pointer("/params/turn/status")?.as_str()?;
    let error = message
        .pointer("/params/turn/error/message")
        .and_then(Value::as_str)
        .map(str::to_string);
    match status {
        "completed" => Some(("completed", None)),
        "interrupted" => Some(("cancelled", None)),
        "failed" => Some(("failed", error)),
        _ => None,
    }
}

pub fn runtime_error(message: &Value) -> Option<String> {
    if message.get("method")?.as_str()? != "error" {
        return None;
    }
    if message
        .pointer("/params/willRetry")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    message
        .pointer("/params/error/message")
        .or_else(|| message.pointer("/error/message"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{completed_run_state, provider_model, runtime_error, starts_tool, usage_snapshot};

    #[test]
    fn parses_usage_without_provider_data_leaking_into_domain_fields() {
        let message = json!({
            "method": "thread/tokenUsage/updated",
            "params": { "tokenUsage": {
                "last": {
                    "inputTokens": 120,
                    "outputTokens": 30,
                    "cachedInputTokens": 50,
                    "cacheWriteInputTokens": 10,
                    "reasoningOutputTokens": 5,
                    "totalTokens": 150
                },
                "total": { "inputTokens": 9999, "outputTokens": 9999, "cachedInputTokens": 9999 },
                "modelContextWindow": 200000
            }}
        });
        let usage = usage_snapshot(&message).expect("usage should parse");
        assert_eq!(usage.input_tokens, Some(120));
        assert_eq!(usage.cached_tokens, Some(50));
        assert_eq!(usage.cache_write_tokens, Some(10));
        assert_eq!(usage.reasoning_output_tokens, Some(5));
        assert_eq!(usage.total_tokens, Some(150));
        assert_eq!(usage.context_tokens, Some(200000));
    }

    #[test]
    fn detects_tool_and_completion_events() {
        assert!(starts_tool(&json!({
            "method": "item/started",
            "params": { "item": { "type": "commandExecution" }}
        })));
        assert_eq!(
            completed_run_state(&json!({
                "method": "turn/completed",
                "params": { "turn": { "status": "interrupted" }}
            })),
            Some(("cancelled", None))
        );
    }

    #[test]
    fn retryable_provider_errors_are_not_terminal() {
        let retrying = json!({
            "method": "error",
            "params": {
                "error": { "message": "Reconnecting... 2/5" },
                "willRetry": true
            }
        });
        let terminal = json!({
            "method": "error",
            "params": {
                "error": { "message": "Connection failed." },
                "willRetry": false
            }
        });

        assert_eq!(runtime_error(&retrying), None);
        assert_eq!(
            runtime_error(&terminal).as_deref(),
            Some("Connection failed.")
        );
    }

    #[test]
    fn parses_claude_result_usage_and_initial_model() {
        let usage = usage_snapshot(&json!({
            "type": "result",
            "usage": {
                "input_tokens": 100,
                "cache_read_input_tokens": 400,
                "cache_creation_input_tokens": 50,
                "output_tokens": 25
            }
        }))
        .expect("Claude usage should parse");
        assert_eq!(usage.input_tokens, Some(550));
        assert_eq!(usage.cached_tokens, Some(400));
        assert_eq!(usage.cache_write_tokens, Some(50));
        assert_eq!(usage.output_tokens, Some(25));
        assert_eq!(usage.total_tokens, Some(575));
        assert_eq!(
            provider_model(&json!({
                "type": "system",
                "subtype": "init",
                "model": "claude-sonnet-5"
            })),
            Some("claude-sonnet-5")
        );
    }

    #[test]
    fn parses_openai_compatible_usage_and_exact_model() {
        let usage = usage_snapshot(&json!({
            "type": "openai_compatible_usage",
            "usage": {
                "prompt_tokens": 18,
                "completion_tokens": 4,
                "total_tokens": 22
            }
        }))
        .expect("compatible usage should parse");
        assert_eq!(usage.input_tokens, Some(18));
        assert_eq!(usage.output_tokens, Some(4));
        assert_eq!(usage.total_tokens, Some(22));
        assert_eq!(
            provider_model(&json!({
                "type": "openai_compatible_init",
                "model": "deepseek-v4-flash-0731-spark"
            })),
            Some("deepseek-v4-flash-0731-spark")
        );
    }
}
