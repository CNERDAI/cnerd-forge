// @vitest-environment jsdom

import { useState } from "react";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { AgentExecutionTarget } from "../modules/core/types";
import { ExecutionTargetFields } from "./ExecutionTargetFields";

const connections = [
  {
    id: "codex-cli",
    providerId: "codex",
    name: "Codex CLI",
    connectionKind: "local_cli",
    available: true,
    authenticated: true,
    isDefault: true,
    setupSummary: "Ready",
    statusDetail: null,
  },
  {
    id: "openai-compatible-endpoint",
    providerId: "openai-compatible",
    name: "ASUS GX10",
    connectionKind: "openai_compatible_http",
    available: true,
    authenticated: true,
    isDefault: true,
    setupSummary: "Ready",
    statusDetail: null,
  },
  {
    id: "claude-cli",
    providerId: "anthropic",
    name: "Claude Code CLI",
    connectionKind: "local_cli",
    available: true,
    authenticated: true,
    isDefault: true,
    setupSummary: "Ready",
    statusDetail: null,
  },
];

const codexTarget: AgentExecutionTarget = {
  providerId: "codex",
  connectionId: "codex-cli",
  modelPolicy: "pinned",
  modelId: "gpt-test",
  reasoningEffort: "high",
};

afterEach(cleanup);

function Harness({ retry = vi.fn() }: { retry?: () => void }) {
  const [target, setTarget] = useState<AgentExecutionTarget | null>(
    codexTarget,
  );
  return (
    <ExecutionTargetFields
      target={target}
      onChange={setTarget}
      connections={connections}
      modelsByTarget={{
        "codex:codex-cli": [
          {
            id: "gpt-test",
            displayName: "GPT Test",
            description: "Fixture",
            isDefault: true,
            inputModalities: ["text"],
            supportedEfforts: ["low", "high"],
          },
        ],
      }}
      onRetryModels={retry}
    />
  );
}

describe("ExecutionTargetFields", () => {
  it("offers Astra and only the reasoning efforts returned by Codex", () => {
    const onChange = vi.fn();
    render(
      <ExecutionTargetFields
        target={{
          ...codexTarget,
          modelId: "gpt-6-astra",
          reasoningEffort: "high",
        }}
        onChange={onChange}
        connections={connections}
        modelsByTarget={{
          "codex:codex-cli": [
            {
              id: "gpt-6-astra",
              displayName: "GPT-6 Astra",
              description: "Astra",
              isDefault: true,
              inputModalities: ["text", "image"],
              supportedEfforts: [
                "low",
                "medium",
                "high",
                "xhigh",
                "max",
                "ultra",
              ],
            },
          ],
        }}
      />,
    );
    const model = screen.getByRole("combobox", {
      name: "Model",
    }) as HTMLSelectElement;
    expect(model.value).toBe("gpt-6-astra");
    expect(model.selectedOptions[0].textContent).toBe("GPT-6 Astra");
    const reasoning = screen.getByRole("combobox", { name: "Reasoning" });
    expect(
      Array.from(reasoning.querySelectorAll("option")).map(
        (option) => option.value,
      ),
    ).toEqual(["auto", "low", "medium", "high", "xhigh", "max", "ultra"]);
    fireEvent.change(reasoning, { target: { value: "max" } });
    expect(onChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        modelId: "gpt-6-astra",
        reasoningEffort: "max",
      }),
    );
  });

  it("lists Auto before connection-compatible models", () => {
    render(<Harness />);
    const model = screen.getByRole("combobox", { name: "Model" });
    expect(
      Array.from(model.querySelectorAll("option")).map(
        (option) => option.textContent,
      ),
    ).toEqual(["Auto", "GPT Test"]);
  });

  it("clears incompatible model and reasoning when the provider changes", () => {
    render(<Harness />);
    fireEvent.change(screen.getByRole("combobox", { name: "Provider" }), {
      target: { value: "anthropic" },
    });
    expect(
      (screen.getByRole("combobox", { name: "Model" }) as HTMLSelectElement)
        .value,
    ).toBe("auto");
    expect(
      (
        screen.getByRole("combobox", {
          name: "Reasoning",
        }) as HTMLSelectElement
      ).value,
    ).toBe("auto");
    expect(
      (
        screen.getByRole("combobox", {
          name: "Connection",
        }) as HTMLSelectElement
      ).value,
    ).toBe("claude-cli");
  });

  it("selects the dedicated connection for an OpenAI-compatible provider", () => {
    render(<Harness />);
    fireEvent.change(screen.getByRole("combobox", { name: "Provider" }), {
      target: { value: "openai-compatible" },
    });
    expect(
      (
        screen.getByRole("combobox", {
          name: "Connection",
        }) as HTMLSelectElement
      ).value,
    ).toBe("openai-compatible-endpoint");
  });

  it("keeps Auto available and exposes Retry when a catalog fails", () => {
    const retry = vi.fn();
    render(
      <ExecutionTargetFields
        target={{ ...codexTarget, modelPolicy: "auto", modelId: null }}
        onChange={vi.fn()}
        connections={connections}
        modelsByTarget={{}}
        modelCatalogErrors={{ "codex:codex-cli": "offline" }}
        onRetryModels={retry}
      />,
    );
    const model = screen.getByRole("combobox", { name: "Model" });
    expect(model.querySelector('option[value="auto"]')).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(retry).toHaveBeenCalledWith("codex", "codex-cli");
  });

  it("requires an explicit provider for a new profile target", () => {
    const onChange = vi.fn();
    render(
      <ExecutionTargetFields
        target={null}
        onChange={onChange}
        connections={connections}
        modelsByTarget={{}}
        providerRequired
      />,
    );
    const provider = screen.getByRole("combobox", { name: "Provider *" });
    expect((provider as HTMLSelectElement).value).toBe("");
    expect(provider.getAttribute("aria-invalid")).toBe("true");
  });
});
