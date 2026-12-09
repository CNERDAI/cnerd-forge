import { useEffect, useRef } from "react";

interface PaneResizeHandleProps {
  side: "left" | "right";
  value: number;
  min: number;
  max: number;
  defaultValue: number;
  onResize: (value: number) => void;
}

const KEYBOARD_STEP = 16;

export function PaneResizeHandle({
  side,
  value,
  min,
  max,
  defaultValue,
  onResize,
}: PaneResizeHandleProps) {
  const dragStart = useRef<{ x: number; value: number } | null>(null);

  useEffect(
    () => () => document.body.classList.remove("is-resizing-panes"),
    [],
  );

  function finishDrag(event: React.PointerEvent<HTMLDivElement>) {
    if (!dragStart.current) return;
    dragStart.current = null;
    document.body.classList.remove("is-resizing-panes");
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }

  return (
    <div
      className={`pane-resizer pane-resizer-${side}`}
      role="separator"
      aria-label={`Resize ${side} pane`}
      aria-orientation="vertical"
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
      aria-valuetext={`${Math.round(value)} pixels`}
      tabIndex={0}
      title={`Drag to resize the ${side} pane. Double-click to reset.`}
      onDoubleClick={() => onResize(defaultValue)}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        dragStart.current = { x: event.clientX, value };
        event.currentTarget.setPointerCapture(event.pointerId);
        document.body.classList.add("is-resizing-panes");
      }}
      onPointerMove={(event) => {
        if (!dragStart.current) return;
        const delta = event.clientX - dragStart.current.x;
        onResize(dragStart.current.value + (side === "left" ? delta : -delta));
      }}
      onPointerUp={finishDrag}
      onPointerCancel={finishDrag}
      onKeyDown={(event) => {
        const direction = side === "left" ? 1 : -1;
        if (event.key === "ArrowLeft") {
          event.preventDefault();
          onResize(value - KEYBOARD_STEP * direction);
        } else if (event.key === "ArrowRight") {
          event.preventDefault();
          onResize(value + KEYBOARD_STEP * direction);
        } else if (event.key === "Home") {
          event.preventDefault();
          onResize(min);
        } else if (event.key === "End") {
          event.preventDefault();
          onResize(max);
        }
      }}
    />
  );
}
