// Injected only by the native-qa feature. Retried probes never rerun assertions.
(() => {
  const attempt = __CNERD_QA_ATTEMPT__;
  if (
    window.__cnerdQaOutgoing === attempt ||
    new URL(location.href).searchParams.get("_cnerdQaQualityAttempt") !==
      attempt ||
    document.readyState === "loading" ||
    typeof window.__TAURI_INTERNALS__?.invoke !== "function"
  )
    return;
  let state = window.__cnerdQaQuality;
  if (state?.attempt === attempt) {
    if (state.report && !state.delivered && !state.delivering) state.deliver();
    return;
  }
  state = window.__cnerdQaQuality = {
    attempt,
    delivering: false,
    delivered: false,
  };
  state.deliver = async () => {
    state.delivering = true;
    try {
      await window.__TAURI_INTERNALS__.invoke(
        "qa_quality_ui_report",
        state.report,
      );
      state.delivered = true;
    } catch (error) {
      state.lastDeliveryError = String(error);
    } finally {
      state.delivering = false;
    }
  };
  window.__TAURI_INTERNALS__
    .invoke("qa_quality_ui_report", { attempt, stage: "started" })
    .catch(() => {});
  void (async () => {
    const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    let report;
    try {
      let panel;
      for (let i = 0; i < 160; i++) {
        panel = document.querySelector('[aria-label="Task quality"]');
        if (panel && panel.textContent.includes("needs verification")) break;
        await pause(50);
      }
      if (!panel)
        throw Error("Quality summary absent from the native task view");
      if (!panel.textContent.includes("needs verification"))
        throw Error("Finished response incorrectly described as verified");
      const details = [...panel.querySelectorAll("details")].find((e) =>
        e.querySelector("summary")?.textContent.includes("Verify, review"),
      );
      if (!details) throw Error("Quality decision details missing");
      details.open = true;
      const note = panel.querySelector("textarea");
      if (!note || !document.querySelector('label[for="' + note.id + '"]'))
        throw Error("Observation has no accessible label");
      note.focus();
      if (document.activeElement !== note)
        throw Error("Observation cannot receive keyboard focus");
      const accept = [...panel.querySelectorAll("button")].find(
        (b) => b.textContent === "Accept deliverable",
      );
      if (!accept?.disabled) throw Error("Unverified task allows acceptance");
      const refresh = [...panel.querySelectorAll("button")].find(
        (b) => b.textContent === "Refresh",
      );
      refresh.focus();
      if (document.activeElement !== refresh)
        throw Error("Refresh cannot receive keyboard focus");
      refresh.click();
      await pause(250);
      if (!panel.textContent.includes("needs verification"))
        throw Error("Refresh lost the blocked state");
      report = {
        pass: true,
        checks: [
          "native task quality label",
          "finished response is unverified",
          "acceptance disabled",
          "observation label and keyboard focus",
          "refresh focus and recovery",
        ],
      };
    } catch (error) {
      report = {
        pass: false,
        error: String(error),
        body: (
          document.body?.innerText ??
          document.body?.textContent ??
          ""
        ).slice(0, 5000),
      };
    }

    state.report = { ...report, attempt, stage: "complete" };
    await state.deliver();
  })();
})();
