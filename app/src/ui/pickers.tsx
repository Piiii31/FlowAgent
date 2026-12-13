import {
  EFFORT_NAMES,
  effortsFor,
  family,
  modelAbout,
  MODELS,
  type ModelChoice,
} from "../flow/models";
import { ModelArt } from "./art";
import { Picker, type PickerOption } from "./kit/Picker";

const GROUPS: Record<ModelChoice["group"], string> = {
  newest: "Newest",
  fixed: "A fixed version",
};

const model = (id: string, label: string, group?: string): PickerOption => ({
  value: id,
  label,
  group,
  about: modelAbout(id || undefined),
  art: <ModelArt family={family(id)} />,
});

export function ModelPicker(props: {
  value: string | undefined;
  onChange: (model: string) => void;
  label: string;
  /** What leaving it empty is called here. */
  unset?: string;
}) {
  const custom = props.value && !MODELS.some((m) => m.id === props.value) ? props.value : null;
  return (
    <Picker
      label={props.label}
      value={props.value ?? ""}
      onChange={props.onChange}
      options={[
        model("", props.unset ?? "Default model"),
        ...MODELS.map((m) => model(m.id, m.name, GROUPS[m.group])),
        ...(custom ? [model(custom, custom)] : []),
      ]}
    />
  );
}

/** How much the model thinks: only the levels it has. */
export function EffortPicker(props: {
  model: string | undefined;
  value: string | undefined;
  onChange: (effort: string) => void;
  label: string;
  prefix?: string;
}) {
  const levels = effortsFor(props.model);
  return (
    <Picker
      label={props.label}
      prefix={props.prefix}
      value={levels.find((level) => level === props.value) ?? ""}
      onChange={props.onChange}
      options={[
        { value: "", label: "Default" },
        ...levels.map((level) => ({ value: level, label: EFFORT_NAMES[level] })),
      ]}
    />
  );
}
