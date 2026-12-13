import type { ReactNode } from "react";
import type { SetupId, SetupStep } from "../../flow/setup";
import { GithubMark } from "../GithubMark";
import { Check, FolderDuo as Folder, PlayDuo as Play, SparkleDuo as Sparkle } from "../icons";
import { Waves } from "../Waves";

const ICONS: Record<SetupId, ReactNode> = {
  claude: <Sparkle size={17} aria-hidden="true" />,
  folder: <Folder size={17} aria-hidden="true" />,
  run: <Play size={17} aria-hidden="true" />,
  github: <GithubMark size={16} />,
};

/** The few things to do before FlowAgent is useful, each with its own button. */
export function SetupCard(props: {
  steps: SetupStep[];
  done: number;
  total: number;
  onAct: (id: SetupId) => void;
  onHide: () => void;
}) {
  const percent = Math.round((props.done / props.total) * 100);
  return (
    <section className="card setup" aria-labelledby="setup-title">
      <Waves />
      <header>
        <h2 id="setup-title">Set up FlowAgent</h2>
        <span className="hint">
          {props.done} of {props.total}
        </span>
        <button type="button" className="btn btn-quiet btn-small ml-auto" onClick={props.onHide}>
          Hide
        </button>
      </header>
      <div
        className="setup-bar"
        role="progressbar"
        aria-label="Set-up progress"
        aria-valuemin={0}
        aria-valuemax={props.total}
        aria-valuenow={props.done}
      >
        <span style={{ width: `${percent}%` }} />
      </div>
      <ol className="setup-steps">
        {props.steps.map((step) => (
          <li key={step.id} data-done={step.done || undefined}>
            <span className="badge" data-tone={step.done ? "lime" : "amber"}>
              {step.done ? <Check size={17} aria-hidden="true" /> : ICONS[step.id]}
            </span>
            <span className="setup-text">
              <strong>{step.title}</strong>
              <span className="hint">{step.about}</span>
            </span>
            {step.action && (
              <button type="button" className="btn btn-small" onClick={() => props.onAct(step.id)}>
                {step.action}
              </button>
            )}
          </li>
        ))}
      </ol>
    </section>
  );
}
