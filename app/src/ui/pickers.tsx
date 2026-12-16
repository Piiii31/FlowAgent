import { useContext } from "react";
import {
  EFFORT_NAMES,
  effortsFor,
  modelAbout,
  MODELS,
  type ModelChoice,
} from "../flow/models";
import { describeProvider } from "../flow/providerState";
import { joinModel, PROVIDERS } from "../flow/providers";
import { ModelMark } from "./art";
import { ProviderArt } from "./brand";
import { Plus } from "./icons";
import { Picker, type PickerOption } from "./kit/Picker";
import { OtherModelsLink, ProviderModels } from "./providerModels";

/** The last entry of the list, which opens the page where other models are set up. */
export const ADD_OTHER_MODELS = "+add-other-models";

const GROUPS: Record<ModelChoice["group"], string> = {
  newest: "Newest",
  fixed: "A fixed version",
};

const model = (id: string, label: string, group?: string, about?: string): PickerOption => ({
  value: id,
  label,
  group,
  about: about ?? modelAbout(id || undefined),
  art: <ModelMark model={id} />,
});

/**
 * Everything a step can be given: Claude's models, then the models found on the
 * other providers, each group under the provider's name with what it costs. A
 * model a flow already has stays in the list even if no list holds it. With
 * `more`, the list ends with a way to add models of another provider.
 */
export function modelOptions(
  value: string | undefined,
  unset: string,
  found: Record<string, string[]>,
  more = false,
): PickerOption[] {
  const others = PROVIDERS.filter((info) => info.id !== "claude").flatMap((info) =>
    (found[info.id] ?? []).map((name) => ({
      ...model(joinModel(info.id, name), name, info.label, describeProvider(info)),
      groupArt: <ProviderArt provider={info.id} />,
    })),
  );
  const listed = (id: string) => MODELS.some((m) => m.id === id) || others.some((o) => o.value === id);
  const custom = value && !listed(value) ? value : null;
  return [
    model("", unset),
    ...MODELS.map((m) => model(m.id, m.name, GROUPS[m.group])),
    ...others,
    ...(custom ? [model(custom, custom)] : []),
    ...(more
      ? [
          {
            value: ADD_OTHER_MODELS,
            label: "Add other models…",
            about: "Gemini, Codex, Ollama, or any model with your own key",
            group: "More",
            art: (
              <span className="art art-name" data-tone="lime" aria-hidden="true">
                <Plus size={15} />
              </span>
            ),
          },
        ]
      : []),
  ];
}

export function ModelPicker(props: {
  value: string | undefined;
  onChange: (model: string) => void;
  label: string;
  /** What leaving it empty is called here. */
  unset?: string;
}) {
  const found = useContext(ProviderModels);
  const addOther = useContext(OtherModelsLink);
  return (
    <Picker
      label={props.label}
      value={props.value ?? ""}
      // The last entry is a way in, not a model: the choice stays where it was.
      onChange={(next) => (next === ADD_OTHER_MODELS ? addOther?.() : props.onChange(next))}
      options={modelOptions(props.value, props.unset ?? "Default model", found, Boolean(addOther))}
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
