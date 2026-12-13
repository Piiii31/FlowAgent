import { useId } from "react";
import type { Settings } from "../flow/settings";

type Theme = Settings["theme"];

const THEMES: { value: Theme; name: string; about: string }[] = [
  { value: "system", name: "System", about: "Follows your computer" },
  { value: "light", name: "Light", about: "Bright panels" },
  { value: "dark", name: "Dark", about: "Easy at night" },
];

/** Three small pictures of the app, one for each look. */
export function ThemePicker(props: { value: Theme; onChange: (theme: Theme) => void }) {
  const name = useId();
  return (
    <div className="theme-picker" role="radiogroup" aria-label="Theme">
      {THEMES.map((theme) => (
        <label key={theme.value} className="theme-card">
          <input
            type="radio"
            name={name}
            value={theme.value}
            checked={props.value === theme.value}
            onChange={() => props.onChange(theme.value)}
          />
          <span className="theme-sample" data-look={theme.value} aria-hidden="true">
            <i className="sample-side" />
            <i className="sample-line sample-line-a" />
            <i className="sample-line sample-line-b" />
            <i className="sample-chip" />
          </span>
          <span className="theme-name">{theme.name}</span>
          <span className="hint">{theme.about}</span>
        </label>
      ))}
    </div>
  );
}
