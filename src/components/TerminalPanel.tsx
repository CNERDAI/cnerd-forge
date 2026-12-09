import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { Eraser, RefreshCw, SquareTerminal, X } from "lucide-react";
import type { Environment, Project } from "../modules/core/types";
import { backend, errorMessage } from "../modules/persistence/backend";

interface TerminalOutputEvent {
  sessionId: string;
  data: string;
}

interface TerminalExitEvent {
  sessionId: string;
}

type TerminalStatus = "starting" | "ready" | "exited" | "error";

export function TerminalPanel({
  project,
  environment,
  onClose,
}: {
  project: Project;
  environment?: Environment | null;
  onClose: () => void;
}) {
  const containerRef = useRef<HTMLDivElement>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const [status, setStatus] = useState<TerminalStatus>("starting");
  const [restartKey, setRestartKey] = useState(0);

  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    let disposed = false;
    let activeSessionId: string | null = null;
    let outputUnlisten: (() => void) | undefined;
    let exitUnlisten: (() => void) | undefined;
    const pendingExits = new Set<string>();
    const pendingOutput: TerminalOutputEvent[] = [];
    const terminal = new Terminal({
      allowProposedApi: false,
      convertEol: true,
      cursorBlink: true,
      cursorStyle: "bar",
      fontFamily:
        '"SFMono-Regular", "SF Mono", Menlo, Monaco, Consolas, monospace',
      fontSize: 12,
      lineHeight: 1.22,
      scrollback: 5000,
      theme: {
        background: "#0b0d11",
        foreground: "#d8dee9",
        cursor: "#79a8ff",
        selectionBackground: "#29446f",
        black: "#1b1f27",
        brightBlack: "#697386",
        red: "#ff7b86",
        brightRed: "#ff9aa3",
        green: "#70d6a3",
        brightGreen: "#8be9b6",
        yellow: "#e6c56c",
        brightYellow: "#f1d98c",
        blue: "#79a8ff",
        brightBlue: "#9abfff",
        magenta: "#c49bff",
        brightMagenta: "#d5b7ff",
        cyan: "#72c7d4",
        brightCyan: "#93dbe5",
        white: "#d8dee9",
        brightWhite: "#f5f7fa",
      },
    });
    const fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);
    terminal.open(container);
    terminalRef.current = terminal;
    setStatus("starting");

    const resize = () => {
      if (disposed) return;
      try {
        fitAddon.fit();
        if (activeSessionId && terminal.rows > 1 && terminal.cols > 1) {
          void backend.resizeProjectTerminal(
            activeSessionId,
            terminal.rows,
            terminal.cols,
          );
        }
      } catch {
        // The panel may be closing while ResizeObserver delivers its final entry.
      }
    };
    const resizeObserver = new ResizeObserver(resize);
    resizeObserver.observe(container);
    const inputDisposable = terminal.onData((data) => {
      if (!activeSessionId) return;
      void backend
        .writeProjectTerminal(activeSessionId, data)
        .catch(() => setStatus("error"));
    });

    void (async () => {
      try {
        const stopOutputListener = await listen<TerminalOutputEvent>(
          "terminal://output",
          ({ payload }) => {
            if (!activeSessionId) {
              pendingOutput.push(payload);
            } else if (payload.sessionId === activeSessionId) {
              terminal.write(payload.data);
            }
          },
        );
        if (disposed) {
          stopOutputListener();
          return;
        }
        outputUnlisten = stopOutputListener;
        const stopExitListener = await listen<TerminalExitEvent>(
          "terminal://exit",
          ({ payload }) => {
            if (!activeSessionId) pendingExits.add(payload.sessionId);
            else if (payload.sessionId === activeSessionId) setStatus("exited");
          },
        );
        if (disposed) {
          stopExitListener();
          return;
        }
        exitUnlisten = stopExitListener;
        const session = await backend.startProjectTerminal(
          project.id,
          environment?.id,
        );
        if (disposed) {
          await backend.stopProjectTerminal(session.id);
          return;
        }
        activeSessionId = session.id;
        pendingOutput
          .filter((output) => output.sessionId === session.id)
          .forEach((output) => terminal.write(output.data));
        setStatus(pendingExits.has(session.id) ? "exited" : "ready");
        pendingExits.clear();
        window.requestAnimationFrame(() => {
          resize();
          terminal.focus();
        });
      } catch (error) {
        if (!disposed) {
          terminal.writeln(
            `\r\nTerminal could not start: ${errorMessage(error)}`,
          );
          setStatus("error");
        }
      }
    })();

    return () => {
      disposed = true;
      resizeObserver.disconnect();
      inputDisposable.dispose();
      outputUnlisten?.();
      exitUnlisten?.();
      terminal.dispose();
      terminalRef.current = null;
      if (activeSessionId) void backend.stopProjectTerminal(activeSessionId);
    };
  }, [environment?.id, project.id, restartKey]);

  return (
    <section className="project-terminal" aria-label="Project terminal">
      <header className="project-terminal-header">
        <div className="project-terminal-title">
          <SquareTerminal size={14} aria-hidden="true" />
          <strong>Terminal</strong>
          <span className={`terminal-status is-${status}`}>{status}</span>
        </div>
        <code title={environment?.workspacePath ?? project.workspacePath}>
          {environment?.workspacePath ?? project.workspacePath}
        </code>
        <div className="project-terminal-actions">
          <button
            type="button"
            onClick={() => terminalRef.current?.clear()}
            aria-label="Clear terminal"
            title="Clear terminal"
          >
            <Eraser size={13} />
          </button>
          <button
            type="button"
            onClick={() => setRestartKey((value) => value + 1)}
            aria-label="Restart terminal"
            title="Restart terminal"
          >
            <RefreshCw size={13} />
          </button>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close terminal"
            title="Close terminal"
          >
            <X size={14} />
          </button>
        </div>
      </header>
      <div className="project-terminal-surface" ref={containerRef} />
    </section>
  );
}
