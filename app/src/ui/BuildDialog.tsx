import { useEffect, useState } from "react";
import { api, type AppInfo, type BuildRequest } from "../api";
import { validEffort } from "../flow/models";
import { Dialog } from "./Dialog";
import { Check, EffortSelect, ModelSelect, NumberField } from "./fields";
import type { SkillChoice } from "./Extras";
import { Brain, Cpu } from "./icons";

const REMEMBERED = "flowagent.apps";

interface Options {
  model: string;
  effort: string;
  budgetUsd: number;
  userSettings: boolean;
}

function remembered(defaultModel: string | null): Options {
  const first = { model: defaultModel ?? "sonnet", effort: "medium", budgetUsd: 2, userSettings: false };
  try {
    return { ...first, ...JSON.parse(localStorage.getItem(REMEMBERED) ?? "{}") };
  } catch {
    return first;
  }
}

/** Asks what a new app should do, or what to change in one there is. */
export function BuildDialog(props: {
  /** The app to change, or `null` for a new one. */
  app: AppInfo | null;
  /** The received app to put together with it. */
  combine?: string;
  folder: string;
  defaultModel: string | null;
  onCancel: () => void;
  onBuild: (request: BuildRequest) => void;
}) {
  const { app, combine } = props;
  const [message, setMessage] = useState(combine ? "Put both sets of changes together." : "");
  const [options, setOptions] = useState(() => remembered(props.defaultModel));
  const [skills, setSkills] = useState<SkillChoice[]>([]);
  const [ticked, setTicked] = useState<string[]>([]);

  useEffect(() => {
    void api.skillChoices(props.folder).then(setSkills, () => setSkills([]));
  }, [props.folder]);

  const set = (patch: Partial<Options>) => {
    const next = { ...options, ...patch };
    setOptions(next);
    localStorage.setItem(REMEMBERED, JSON.stringify(next));
  };

  return (
    <Dialog
      title={combine ? `Combine into ${app?.name}` : app ? `Change ${app.name}` : "Build an app"}
      onClose={props.onCancel}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!message.trim() || !props.folder}
            onClick={() =>
              props.onBuild({
                ...options,
                id: app?.id ?? null,
                message,
                skills: ticked,
                folder: props.folder,
                combine: combine ?? null,
              })
            }
          >
            {combine ? "Combine" : app ? "Change it" : "Build it"}
          </button>
        </>
      }
    >
      <textarea
        className="field"
        aria-label={app ? "What should change?" : "What should the app do?"}
        placeholder={
          app
            ? "Add a field for the customer's birthday and show who has one this month."
            : "A list of my customers, where each one stands, and when we last spoke."
        }
        rows={4}
        autoFocus
        value={message}
        onChange={(e) => setMessage(e.target.value)}
      />
      <p className="hint mt-1">
        {app
          ? "What you saved in it stays. The version you have now is kept, so you can go back."
          : "Claude writes the app, then FlowAgent tries it in a hidden window. You get it only if it works."}
      </p>
      <div className="mt-2 grid grid-cols-2 gap-2">
        <label className="pick">
          <Cpu size={16} aria-hidden="true" />
          <ModelSelect
            label="Claude's model for building"
            unset={null}
            value={options.model}
            onChange={(model) => set({ model, effort: validEffort(model, options.effort) ?? "medium" })}
          />
        </label>
        <label className="pick">
          <Brain size={16} aria-hidden="true" />
          <EffortSelect
            label="How much Claude thinks while building"
            unset={null}
            model={options.model}
            value={options.effort}
            onChange={(effort) => set({ effort })}
          />
        </label>
      </div>
      <div className="mt-2">
        <span className="label">Spending limit, in dollars</span>
        <NumberField
          label="Spending limit, in dollars"
          value={options.budgetUsd}
          min={0.1}
          step={0.5}
          onChange={(budgetUsd) => budgetUsd !== undefined && set({ budgetUsd })}
        />
      </div>
      <details className="more mt-2">
        <summary>More</summary>
        {skills.length > 0 && (
          <fieldset className="build-skills">
            <legend className="label">Skills Claude should follow</legend>
            {skills.map((skill) => (
              <Check
                key={skill.name}
                label={skill.name}
                hint={skill.about}
                checked={ticked.includes(skill.name)}
                onChange={(on) =>
                  setTicked(on ? [...ticked, skill.name] : ticked.filter((name) => name !== skill.name))
                }
              />
            ))}
          </fieldset>
        )}
        <Check
          checked={options.userSettings}
          onChange={(userSettings) => set({ userSettings })}
          label="Use my own Claude Code settings"
        />
        <p className="hint">Rules for every app go in Settings, under Instructions for apps.</p>
      </details>
    </Dialog>
  );
}
