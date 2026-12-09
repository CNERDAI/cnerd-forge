import type { ReactNode } from "react";
import { ChevronDown } from "lucide-react";

interface InspectorSectionProps {
  id: string;
  label: string;
  icon: ReactNode;
  expanded: boolean;
  className?: string;
  trailing?: ReactNode;
  onToggle: () => void;
  children: ReactNode;
}

export function InspectorSection({
  id,
  label,
  icon,
  expanded,
  className = "",
  trailing,
  onToggle,
  children,
}: InspectorSectionProps) {
  const headingId = `${id}-heading`;
  const contentId = `${id}-content`;

  return (
    <section
      className={`inspector-section ${className}${expanded ? " is-expanded" : " is-collapsed"}`}
      aria-labelledby={headingId}
    >
      <div className="inspector-heading">
        <button
          className="inspector-disclosure"
          type="button"
          aria-expanded={expanded}
          aria-controls={contentId}
          onClick={onToggle}
        >
          <ChevronDown size={13} aria-hidden="true" />
          <span id={headingId} className="inspector-disclosure-label">
            {icon}
            {label}
          </span>
        </button>
        {trailing && (
          <div className="inspector-heading-trailing">{trailing}</div>
        )}
      </div>
      {expanded && (
        <div id={contentId} className="inspector-section-content">
          {children}
        </div>
      )}
    </section>
  );
}
