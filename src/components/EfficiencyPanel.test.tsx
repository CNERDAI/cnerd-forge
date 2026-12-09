// @vitest-environment jsdom

import { afterEach, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { EfficiencyPanel, type EfficiencyScope } from "./EfficiencyPanel";

afterEach(cleanup);

it("moves receipt scope with conventional tab arrow keys", () => {
  function Fixture() {
    const [scope, setScope] = useState<EfficiencyScope>("run");
    return (
      <EfficiencyPanel
        receipts={null}
        previewDecision={null}
        previewContext={null}
        previewActive={false}
        scope={scope}
        expanded
        onScopeChange={setScope}
        onToggle={() => undefined}
      />
    );
  }

  render(<Fixture />);
  const run = screen.getByRole("tab", { name: "Run" });
  const session = screen.getByRole("tab", { name: "Session" });

  run.focus();
  fireEvent.keyDown(run, { key: "ArrowRight" });

  expect(session.getAttribute("aria-selected")).toBe("true");
  expect(document.activeElement).toBe(session);
});
