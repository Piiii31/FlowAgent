import { useId, type ReactNode } from "react";

/* Native inputs, drawn our way: the keyboard and screen readers already know
   what to do with them. */

export function Switch(props: {
  label: string;
  hint?: ReactNode;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  /** Turning it on lets something do more than it should without asking. */
  danger?: boolean;
}) {
  const hint = useId();
  return (
    <div className="switch-row" data-tone={props.danger ? "danger" : undefined}>
      <label>
        <span>{props.label}</span>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          checked={props.checked}
          disabled={props.disabled}
          aria-describedby={props.hint ? hint : undefined}
          onChange={(event) => props.onChange(event.target.checked)}
        />
      </label>
      {props.hint && (
        <p className="hint" id={hint}>
          {props.hint}
        </p>
      )}
    </div>
  );
}
