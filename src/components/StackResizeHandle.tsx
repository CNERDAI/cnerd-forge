import { useEffect, useRef } from "react";

interface StackResizeHandleProps {
  label: string;
  value: number;
  min: number;
  max: number;
  defaultValue: number;
  onResize: (value: number) => void;
}

const KEYBOARD_STEP = 2;
const KEYBOARD_LARGE_STEP = 8;

function clamp(value: number, min: number, max: number) {
  return Math.min(Math.max(value, min), max);
}

export function StackResizeHandle({
  label,
  value,
  min,
  max,
  defaultValue,
  onResize,
}: StackResizeHandleProps) {
  const dragStart = useRef<{
    y: number;
    value: number;
    containerHeight: number;
  } | null>(null);

  useEffect(
    () => () => document.body.classList.remove("is-resizing-stacked-panels"),
    [],
  );

  function finishDrag(event: React.PointerEvent<HTMLDivElement>) {
    if (!dragStart.current) return;
    dragStart.current = null;
    document.body.classList.remove("is-resizing-stacked-panels");
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  }

  return (
    <div
      className="stack-resizer"
      role="separator"
      aria-label={label}
      aria-orientation="horizontal"
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={Math.round(value)}
      aria-valuetext={`${Math.round(value)} percent above`}
      tabIndex={0}
      title="Drag up or down to resize. Double-click to reset."
      onDoubleClick={() => onResize(defaultValue)}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        const containerHeight = event.currentTarget.parentElement?.clientHeight;
        if (!containerHeight) return;
        event.preventDefault();
        dragStart.current = { y: event.clientY, value, containerHeight };
        event.currentTarget.setPointerCapture(event.pointerId);
        document.body.classList.add("is-resizing-stacked-panels");
      }}
      onPointerMove={(event) => {
        if (!dragStart.current) return;
        const delta =
          ((event.clientY - dragStart.current.y) /
            dragStart.current.containerHeight) *
          100;
        onResize(clamp(dragStart.current.value + delta, min, max));
      }}
      onPointerUp={finishDrag}
      onPointerCancel={finishDrag}
      onKeyDown={(event) => {
        const step = event.shiftKey ? KEYBOARD_LARGE_STEP : KEYBOARD_STEP;
        if (event.key === "ArrowUp") {
          event.preventDefault();
          onResize(clamp(value - step, min, max));
        } else if (event.key === "ArrowDown") {
          event.preventDefault();
          onResize(clamp(value + step, min, max));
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
