// @vitest-environment jsdom

import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { DefinitionProposalDiff } from "./DefinitionProposalDiff";

afterEach(cleanup);

describe("DefinitionProposalDiff", () => {
  it("starts in Changes view and offers the linked comparison modes", () => {
    render(
      <DefinitionProposalDiff
        current={"# Skill\nOld guidance"}
        proposed={"# Skill\nNew guidance"}
        fileName="SKILL.md"
      />,
    );

    expect(
      screen
        .getByRole("button", { name: "Changes" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
    expect(screen.getByText("Change 1 of 1")).toBeTruthy();
    expect(screen.getByText("Old")).toBeTruthy();
    expect(screen.getByText("New")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Side by side" }));
    expect(screen.getByText("Current draft")).toBeTruthy();
    expect(screen.getByText("Proposed file")).toBeTruthy();
  });

  it("keeps change navigation inside the diff viewport", () => {
    const scrollTo = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "scrollTo", {
      configurable: true,
      value: scrollTo,
    });
    Object.defineProperty(window, "matchMedia", {
      configurable: true,
      value: () => ({ matches: false }),
    });
    render(
      <DefinitionProposalDiff
        current={"one\ntwo\nthree\nfour\nfive"}
        proposed={"one\nTWO\nthree\nFOUR\nfive"}
        fileName="SKILL.md"
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Next change" }));

    expect(scrollTo).toHaveBeenCalledWith({
      top: 0,
      behavior: "smooth",
    });
    expect(screen.getByText("Change 2 of 2")).toBeTruthy();
  });
});
