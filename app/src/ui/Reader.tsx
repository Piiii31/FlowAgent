import { useId } from "react";
import { Answer } from "./Answer";
import { Eye, FileText } from "./icons";
import type { Reading } from "./reading";

/** An answer as formatted text, or as the Markdown that was written. Neither runs anything. */
export function Reader({ text, mode }: { text: string; mode: Reading }) {
  return mode === "preview" ? (
    <Answer text={text} />
  ) : (
    <pre className="mono selectable markdown-source">{text}</pre>
  );
}

export function ReadingToggle(props: { mode: Reading; onChange: (mode: Reading) => void }) {
  const name = useId();
  return (
    <div className="seg" role="radiogroup" aria-label="Read the answer as">
      {(
        [
          ["preview", "Preview", Eye],
          ["markdown", "Markdown", FileText],
        ] as const
      ).map(([value, label, Icon]) => (
        <label key={value}>
          <input
            type="radio"
            name={name}
            value={value}
            checked={props.mode === value}
            onChange={() => props.onChange(value)}
          />
          <span>
            <Icon size={14} aria-hidden="true" /> {label}
          </span>
        </label>
      ))}
    </div>
  );
}
