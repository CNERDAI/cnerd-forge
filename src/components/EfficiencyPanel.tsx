import { Gauge, Info, ScanSearch } from "lucide-react";
import type {
  ContextSelection,
  EfficiencyReceipt,
  EfficiencyReceipts,
  RoutingDecision,
} from "../modules/core/types";
import {
  formatUsdMicros,
  savingsLabel,
  shortTier,
} from "../modules/efficiency/format";
import { compactNumber } from "../modules/telemetry/format";
import { InspectorSection } from "./InspectorSection";

export type EfficiencyScope = "run" | "session" | "project";

interface EfficiencyPanelProps {
  receipts: EfficiencyReceipts | null;
  previewDecision: RoutingDecision | null;
  previewContext: ContextSelection | null;
  previewActive: boolean;
  scope: EfficiencyScope;
  expanded: boolean;
  onScopeChange: (scope: EfficiencyScope) => void;
  onToggle: () => void;
}

export function EfficiencyPanel({
  receipts,
  previewDecision,
  previewContext,
  previewActive,
  scope,
  expanded,
  onScopeChange,
  onToggle,
}: EfficiencyPanelProps) {
  const receipt = receiptForScope(receipts, scope);
  const decision =
    scope === "run" && previewActive
      ? previewDecision
      : (receipt?.routingDecision ?? null);
  const savings =
    previewActive && scope === "run" ? null : receipt?.headlineSavingsUsdMicros;
  const contextReduction = previewActive
    ? (previewContext?.reductionPercent ?? null)
    : (receipt?.contextReductionPercent ?? null);
  const potentialAvoided = previewActive
    ? previewContext
      ? Math.max(
          0,
          Math.ceil(
            (previewContext.candidateBytes - previewContext.selectedBytes) / 4,
          ),
        )
      : null
    : (receipt?.contextPotentialTokensAvoided ?? null);

  return (
    <InspectorSection
      id="inspector-efficiency"
      label="Efficiency"
      icon={<Gauge size={16} aria-hidden="true" />}
      expanded={expanded}
      className="efficiency-section"
      onToggle={onToggle}
      trailing={
        <span className="efficiency-state">
          {stateLabel(receipt, previewActive, scope)}
        </span>
      }
    >
      <div
        className="efficiency-tabs"
        role="tablist"
        aria-label="Receipt scope"
      >
        {(["run", "session", "project"] as const).map((value) => (
          <button
            key={value}
            type="button"
            role="tab"
            aria-selected={scope === value}
            tabIndex={scope === value ? 0 : -1}
            onClick={() => onScopeChange(value)}
            onKeyDown={(event) => {
              if (
                !["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)
              ) {
                return;
              }
              event.preventDefault();
              const scopes: EfficiencyScope[] = ["run", "session", "project"];
              const currentIndex = scopes.indexOf(value);
              const nextIndex =
                event.key === "Home"
                  ? 0
                  : event.key === "End"
                    ? scopes.length - 1
                    : (currentIndex +
                        (event.key === "ArrowRight" ? 1 : -1) +
                        scopes.length) %
                      scopes.length;
              onScopeChange(scopes[nextIndex]);
              const tabs =
                event.currentTarget.parentElement?.querySelectorAll<HTMLButtonElement>(
                  '[role="tab"]',
                );
              tabs?.[nextIndex]?.focus();
            }}
          >
            {shortTier(value)}
          </button>
        ))}
      </div>

      <div className="efficiency-headline">
        <div>
          <span>Estimated cost</span>
          <strong>
            {previewActive && scope === "run"
              ? "—"
              : formatUsdMicros(receipt?.estimatedCostUsdMicros)}
          </strong>
        </div>
        <div
          className={
            savings !== null && savings !== undefined && savings < 0
              ? "is-premium"
              : "is-saved"
          }
        >
          <span>{savingsLabel(savings)}</span>
          <strong>{formatUsdMicros(savings)}</strong>
        </div>
      </div>

      {decision ? (
        <>
          <div className="efficiency-model" title={decision.modelDisplayName}>
            {decision.requestedOverride
              ? shortTier(decision.resolvedTier)
              : `Auto → ${shortTier(decision.resolvedTier)}`}{" "}
            · {decision.modelDisplayName} ·{" "}
            {decision.effort ?? "provider default"}
          </div>
          <p className="efficiency-reason">
            {decision.reroutedToModelId
              ? `Provider rerouted to ${decision.reroutedToModelId}`
              : decision.reasons[0]}
          </p>
        </>
      ) : (
        <div className="efficiency-empty">
          <Info size={14} aria-hidden="true" />
          <span>
            {scope === "run"
              ? receipt
                ? "Routing decision unavailable for this historical run."
                : "Type a task to preview routing."
              : "No trustworthy usage recorded yet."}
          </span>
        </div>
      )}

      {receipt &&
        !previewActive &&
        receipt.costSource === "unavailable" &&
        receipt.estimatedCostUsdMicros === null && (
          <div className="efficiency-empty">
            <Info size={14} aria-hidden="true" />
            <span>
              Provider cost unavailable. Token and model telemetry are still
              shown; subscription-backed CLI sessions do not report a billable
              API charge.
            </span>
          </div>
        )}

      {scope === "run" &&
        contextReduction !== null &&
        potentialAvoided !== null && (
          <div className="contextguard-receipt-line">
            <ScanSearch size={14} aria-hidden="true" />
            <span>
              {contextReduction.toFixed(1)}% smaller · ~
              {compactNumber(potentialAvoided)} potential tokens avoided
            </span>
          </div>
        )}

      {receipt && !previewActive && (
        <details className="efficiency-details">
          <summary>Receipt details</summary>
          <dl>
            <Detail label="Input" value={compactNumber(receipt.inputTokens)} />
            <Detail
              label="Cached input"
              value={compactNumber(receipt.cachedInputTokens)}
            />
            <Detail
              label="Cache write"
              value={compactNumber(receipt.cacheWriteInputTokens)}
            />
            <Detail
              label="Output"
              value={compactNumber(receipt.outputTokens)}
            />
            <Detail
              label="Reasoning"
              value={compactNumber(receipt.reasoningOutputTokens)}
            />
            <Detail
              label="Routing effect"
              value={formatSigned(receipt.routingSavingsUsdMicros)}
            />
            <Detail
              label="Cache effect"
              value={formatSigned(receipt.cacheSavingsUsdMicros)}
            />
            <Detail
              label="Provider credits"
              value={formatCreditMicros(receipt.providerCreditsMicros)}
            />
            <Detail
              label="Baseline"
              value={decision?.baselineModelDisplayName ?? "—"}
            />
            <Detail label="Rate card" value={receipt.rateCardVersion ?? "—"} />
            <Detail label="Source" value={sourceLabel(receipt.costSource)} />
            <Detail
              label="Coverage"
              value={`${receipt.coveredRunCount} of ${receipt.totalRunCount} runs`}
            />
            <Detail
              label="Updated"
              value={
                receipt.updatedAt
                  ? new Date(receipt.updatedAt).toLocaleString()
                  : "—"
              }
            />
          </dl>
        </details>
      )}
    </InspectorSection>
  );
}

function receiptForScope(
  receipts: EfficiencyReceipts | null,
  scope: EfficiencyScope,
): EfficiencyReceipt | null {
  if (!receipts) return null;
  return scope === "run" ? receipts.run : receipts[scope];
}

function Detail({ label, value }: { label: string; value: string }) {
  return (
    <>
      <dt>{label}</dt>
      <dd title={value}>{value}</dd>
    </>
  );
}

function stateLabel(
  receipt: EfficiencyReceipt | null,
  previewActive: boolean,
  scope: EfficiencyScope,
) {
  if (previewActive && scope === "run") return "Preview";
  if (!receipt) return "No task";
  if (
    receipt.costSource === "unavailable" &&
    receipt.estimatedCostUsdMicros === null
  ) {
    return receipt.totalTokens === null
      ? "Price unavailable"
      : "Historical tokens";
  }
  switch (receipt.state) {
    case "running":
    case "live":
      return "Live estimate";
    case "provider-final":
      return "Provider estimate";
    case "catalog-final":
      return "Catalog fallback";
    case "partial":
      return "Partial totals";
    case "legacy":
      return "Legacy record";
    case "unavailable":
      return "Price unavailable";
    default:
      return receipt.costSource === "provider-estimate"
        ? "Provider estimate"
        : "Recorded";
  }
}

function sourceLabel(source: EfficiencyReceipt["costSource"]) {
  switch (source) {
    case "provider-estimate":
      return "Provider estimate";
    case "catalog-estimate":
      return "Bundled catalog";
    case "mixed-estimate":
      return "Provider + catalog fallback";
    case "legacy":
      return "Legacy — excluded";
    default:
      return "Unavailable";
  }
}

function formatSigned(value: number | null) {
  if (value === null) return "—";
  return `${value < 0 ? "−" : "+"}${formatUsdMicros(value)}`;
}

function formatCreditMicros(value: number | null) {
  if (value === null) return "—";
  return `${new Intl.NumberFormat().format(value / 1_000_000)} credits`;
}
