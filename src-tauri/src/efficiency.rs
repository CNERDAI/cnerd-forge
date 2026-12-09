use crate::core::UsageRecord;

pub const RATE_CARD_VERSION: &str = "2026-09-16";
const LONG_CONTEXT_THRESHOLD: i64 = 272_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostBreakdown {
    pub actual_cost_usd_micros: i64,
    pub uncached_cost_usd_micros: i64,
}

#[derive(Debug, Clone, Copy)]
struct Rates {
    input_usd_micros_per_million: i64,
    cached_usd_micros_per_million: i64,
    output_usd_micros_per_million: i64,
}

pub fn model_cost(model_id: &str, usage: &UsageRecord) -> Option<CostBreakdown> {
    let rates = rates(model_id)?;
    let input = usage.input_tokens.unwrap_or(0).max(0);
    let cached = usage.cached_tokens.unwrap_or(0).max(0).min(input);
    let cache_write = usage
        .cache_write_tokens
        .unwrap_or(0)
        .max(0)
        .min(input.saturating_sub(cached));
    let ordinary_input = input.saturating_sub(cached).saturating_sub(cache_write);
    let output = usage.output_tokens.unwrap_or(0).max(0);
    let long_context = input > LONG_CONTEXT_THRESHOLD;

    let input_multiplier = if long_context { (2, 1) } else { (1, 1) };
    let output_multiplier = if long_context { (3, 2) } else { (1, 1) };
    let ordinary_cost = token_cost(
        ordinary_input,
        rates.input_usd_micros_per_million,
        input_multiplier,
    );
    let cached_cost = token_cost(
        cached,
        rates.cached_usd_micros_per_million,
        input_multiplier,
    );
    let cache_write_cost = token_cost(
        cache_write,
        rates.input_usd_micros_per_million,
        (input_multiplier.0 * 5, input_multiplier.1 * 4),
    );
    let output_cost = token_cost(
        output,
        rates.output_usd_micros_per_million,
        output_multiplier,
    );
    let uncached_input_cost =
        token_cost(input, rates.input_usd_micros_per_million, input_multiplier);
    Some(CostBreakdown {
        actual_cost_usd_micros: ordinary_cost + cached_cost + cache_write_cost + output_cost,
        uncached_cost_usd_micros: uncached_input_cost + output_cost,
    })
}

pub fn savings(
    selected_model_id: &str,
    baseline_model_id: &str,
    usage: &UsageRecord,
) -> Option<(i64, i64)> {
    let selected = model_cost(selected_model_id, usage)?;
    let baseline = model_cost(baseline_model_id, usage)?;
    Some((
        baseline.uncached_cost_usd_micros - selected.uncached_cost_usd_micros,
        selected.uncached_cost_usd_micros - selected.actual_cost_usd_micros,
    ))
}

pub fn potential_tokens_avoided(candidate_bytes: i64, selected_bytes: i64) -> i64 {
    candidate_bytes
        .saturating_sub(selected_bytes)
        .saturating_add(3)
        / 4
}

fn token_cost(tokens: i64, usd_micros_per_million: i64, multiplier: (i64, i64)) -> i64 {
    let numerator =
        i128::from(tokens) * i128::from(usd_micros_per_million) * i128::from(multiplier.0);
    let denominator = 1_000_000_i128 * i128::from(multiplier.1);
    ((numerator + denominator / 2) / denominator)
        .try_into()
        .unwrap_or(i64::MAX)
}

fn rates(model_id: &str) -> Option<Rates> {
    match model_id {
        // Standard API-equivalent estimate; actual Codex charges come from provider telemetry.
        // https://developers.openai.com/api/docs/models/gpt-6-astra
        "gpt-6-astra" => Some(Rates {
            input_usd_micros_per_million: 10_000_000,
            cached_usd_micros_per_million: 1_000_000,
            output_usd_micros_per_million: 50_000_000,
        }),
        "gpt-5.6-luna" => Some(Rates {
            input_usd_micros_per_million: 200_000,
            cached_usd_micros_per_million: 20_000,
            output_usd_micros_per_million: 1_200_000,
        }),
        "gpt-5.6-terra" => Some(Rates {
            input_usd_micros_per_million: 2_000_000,
            cached_usd_micros_per_million: 200_000,
            output_usd_micros_per_million: 12_000_000,
        }),
        "gpt-5.6-sol" => Some(Rates {
            input_usd_micros_per_million: 4_000_000,
            cached_usd_micros_per_million: 400_000,
            output_usd_micros_per_million: 20_000_000,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use crate::core::UsageRecord;

    use super::{model_cost, savings};

    fn usage(input: i64, cached: i64, cache_write: i64, output: i64) -> UsageRecord {
        UsageRecord {
            run_id: "run".into(),
            input_tokens: Some(input),
            output_tokens: Some(output),
            cached_tokens: Some(cached),
            cache_write_tokens: Some(cache_write),
            reasoning_output_tokens: Some(0),
            total_tokens: Some(input + output),
            context_tokens: Some(400_000),
            tool_calls: 0,
            accounting_scope: "turn-last".into(),
            accounting_version: "1".into(),
            calculated_cost_usd_micros: None,
            provider_cost_usd_micros: None,
            provider_credits_micros: None,
            routing_savings_usd_micros: None,
            cache_savings_usd_micros: None,
            cost_source: "catalog-estimate".into(),
            rate_card_version: None,
            finalization_state: "live".into(),
            updated_at: None,
            metadata: Value::Null,
        }
    }

    #[test]
    fn astra_standard_cache_and_long_context_prices() {
        let mixed = model_cost("gpt-6-astra", &usage(100_000, 20_000, 30_000, 10_000)).unwrap();
        assert_eq!(mixed.actual_cost_usd_micros, 1_395_000);
        assert_eq!(mixed.uncached_cost_usd_micros, 1_500_000);
        let boundary = model_cost("gpt-6-astra", &usage(272_000, 0, 0, 10_000)).unwrap();
        assert_eq!(boundary.actual_cost_usd_micros, 3_220_000);
        let long = model_cost("gpt-6-astra", &usage(272_001, 0, 0, 10_000)).unwrap();
        assert_eq!(long.actual_cost_usd_micros, 6_190_020);
        let long_cached =
            model_cost("gpt-6-astra", &usage(300_000, 100_000, 100_000, 10_000)).unwrap();
        assert_eq!(long_cached.actual_cost_usd_micros, 5_450_000);
    }

    #[test]
    fn calculates_normal_cached_and_cache_write_costs() {
        let normal = model_cost("gpt-5.6-terra", &usage(100_000, 0, 0, 100_000)).expect("priced");
        assert_eq!(normal.actual_cost_usd_micros, 1_400_000);

        let cached = model_cost("gpt-5.6-terra", &usage(100_000, 50_000, 0, 0)).expect("priced");
        assert_eq!(cached.actual_cost_usd_micros, 110_000);

        let cache_write =
            model_cost("gpt-5.6-terra", &usage(100_000, 0, 100_000, 0)).expect("priced");
        assert_eq!(cache_write.actual_cost_usd_micros, 250_000);
    }

    #[test]
    fn applies_long_context_multipliers() {
        let cost = model_cost("gpt-5.6-terra", &usage(300_000, 0, 0, 100_000)).expect("priced");
        assert_eq!(cost.actual_cost_usd_micros, 3_000_000);
    }

    #[test]
    fn separates_routing_and_cache_effects_including_premium() {
        let workload = usage(1_000_000, 500_000, 0, 0);
        let (routing, cache) =
            savings("gpt-5.6-luna", "gpt-5.6-terra", &workload).expect("both priced");
        assert_eq!(routing, 3_600_000);
        assert_eq!(cache, 180_000);

        let (premium, _) = savings("gpt-5.6-sol", "gpt-5.6-terra", &workload).expect("both priced");
        assert_eq!(premium, -4_000_000);
    }
}
