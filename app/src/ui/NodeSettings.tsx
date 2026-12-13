import { useState, type ReactNode } from "react";
import { appOf } from "../flow/appUse";
import { references, type Path } from "../flow/graph";
import { groupState, groupTools } from "../flow/permissions";
import { modelName, STEP_ABOUT, STEP_NAMES } from "../flow/labels";
import { supportsAuto } from "../flow/models";
import { moreSummary, withModel } from "../flow/step";
import { onlyAnswers } from "../flow/wire";
import type { AgentNode, DebateNode, Flow, FlowNode, McpServer, Participant, StepMode } from "../flow/types";
import { ConnectorDialog } from "./ConnectorDialog";
import { Extras, type SkillChoice } from "./Extras";
import { CommitText, Field, NumberField, PromptField } from "./fields";
import { ChevronRight, ChevronUp, MessageSquare, Repeat, Trash2, X, Workflow } from "./icons";
import { Switch } from "./kit/controls";
import { IconButton } from "./kit/IconButton";
import { Picker } from "./kit/Picker";
import { MODE_HINTS } from "./modes";
import { EffortPicker, ModelPicker } from "./pickers";
import { STEP_ICONS, STEP_TONES } from "./stepIcons";

interface Props {
  flow: Flow;
  path: Path;
  node: FlowNode;
  skills: SkillChoice[];
  /** The working folder, where Claude Code's own connectors are looked for. */
  folder: string;
  onPatch: (patch: Record<string, unknown>) => void;
  /** Puts a connector in the flow and, with `use`, gives it to who asked. */
  onAddConnector: (
    name: string,
    config: unknown,
    use: (name: string) => Record<string, unknown>,
  ) => void;
  onRename: (to: string) => void;
  onRemove: () => void;
  /** Asks Claude to look for a skill for this step. */
  onFindSkill?: () => void;
  onEnter: () => void;
  /** "Use the web" belongs to the flow, so it is set for every step at once. */
  onWeb: (on: boolean) => void;
  /** You switched on that this step may change the data of one of your apps. */
  onMayChange: (app: string) => void;
}

export function NodeSettings(props: Props) {
  const { node, onPatch } = props;
  const pieces = references(props.flow, props.path, node.id);
  const servers = props.flow.meta.requires.mcp;
  const Icon = STEP_ICONS[node.type];
  // Whose new connector is being added: the step's, or a speaker's.
  const [connectorFor, setConnectorFor] = useState<"step" | number | null>(null);

  const give = (to: "step" | number, name: string): Record<string, unknown> => {
    const added = (mcp: string[] | undefined) => [...new Set([...(mcp ?? []), name])];
    if (node.type === "agent" && to === "step") return { mcp: added(node.mcp) };
    if (node.type !== "debate") return {};
    return {
      participants: node.participants.map((p, i) =>
        i === to ? { ...p, mcp: added(p.mcp) } : p,
      ),
    };
  };

  return (
    <div>
      <div className="step-head step-top">
        <span className="badge badge-big" data-tone={STEP_TONES[node.type]}>
          <Icon size={28} aria-hidden="true" />
        </span>
        <div className="grow">
          <h2 className="sr-only">{STEP_NAMES[node.type]} step</h2>
          <CommitText
            label="Name"
            className="step-name"
            title="Rename this step. Other steps ask for its answer by this name."
            value={node.id}
            onCommit={(to) => props.onRename(to.trim())}
          />
          <p className="hint">{STEP_ABOUT[node.type]}.</p>
        </div>
        <IconButton
          label="Delete step"
          icon={<Trash2 size={16} aria-hidden="true" />}
          className="text-fail"
          onClick={props.onRemove}
        />
      </div>
      {node.type === "agent" && (
        <AgentSettings
          node={node}
          skills={props.skills}
          servers={servers}
          pieces={pieces}
          tools={props.flow.meta.permissions ?? []}
          onWeb={props.onWeb}
          onPatch={onPatch}
          onNewConnector={() => setConnectorFor("step")}
          onFindSkill={props.onFindSkill}
          onMayChange={props.onMayChange}
        />
      )}

      {node.type === "split" && (
        <>
          <span className="label">What each branch gets</span>
          <Picker
            label="What each branch gets"
            value={node.mode}
            onChange={(mode) => onPatch({ mode })}
            options={[
              { value: "same", label: "Same input to each", about: "Every branch reads the same text" },
              { value: "divide", label: "Divide the work", about: "Claude gives each its own part" },
            ]}
          />
          {node.mode === "divide" && (
            <>
              <PromptField
                label="How should the work be divided?"
                rows={4}
                value={node.prompt ?? ""}
                references={pieces}
                onChange={(prompt) => onPatch({ prompt })}
              />
              <span className="label">Model and thinking</span>
              <Row>
                <Model node={node} onPatch={onPatch} />
              </Row>
            </>
          )}
        </>
      )}

      {node.type === "debate" && (
        <DebateSettings
          node={node}
          skills={props.skills}
          servers={servers}
          pieces={pieces}
          onPatch={onPatch}
          onNewConnector={setConnectorFor}
        />
      )}

      {node.type === "merge" && (
        <>
          <PromptField
            label="Extra instructions"
            rows={4}
            value={node.prompt ?? ""}
            references={pieces}
            onChange={(prompt) => onPatch({ prompt })}
          />
          <span className="label">How to join the answers</span>
          <Picker
            label="How to join the answers"
            value={node.strategy}
            onChange={(strategy) => onPatch({ strategy })}
            options={[
              { value: "combine", label: "Combine them", about: "One answer made of them all" },
              { value: "pick_best", label: "Pick the best one", about: "One answer is chosen" },
              { value: "vote", label: "Go with the majority", about: "What most of them say" },
            ]}
          />
          <span className="label">Model and thinking</span>
          <Row>
            <Model node={node} onPatch={onPatch} />
          </Row>
        </>
      )}

      {node.type === "flow" && (
        <>
          <button type="button" className="btn mt-3 w-full" onClick={props.onEnter}>
            <Workflow size={14} aria-hidden="true" /> Open the steps inside
          </button>
          <Field label="What it does" hint="Shown on the card and in the file.">
            <textarea
              className="field"
              rows={3}
              value={node.description ?? ""}
              onChange={(e) => onPatch({ description: e.target.value })}
            />
          </Field>
          <span className="label">Steps inside</span>
          <ul className="inside-list">
            {node.body.nodes.map((inner) => {
              const InnerIcon = STEP_ICONS[inner.type];
              return (
                <li key={inner.id}>
                  <InnerIcon size={14} aria-hidden="true" /> {inner.id}
                </li>
              );
            })}
          </ul>
        </>
      )}

      {node.type === "loop" && (
        <>
          <button type="button" className="btn mt-3 w-full" onClick={props.onEnter}>
            <Repeat size={14} aria-hidden="true" /> Edit the repeated steps
          </button>
          <Field label="Stop when" hint="A judge reads the last answer and checks this.">
            <textarea
              className="field"
              rows={3}
              value={node.until}
              onChange={(e) => onPatch({ until: e.target.value })}
            />
          </Field>
          <Field label="Repeat at most">
            <NumberField
              label="Repeat at most"
              value={node.max_iterations}
              min={1}
              max={50}
              step={1}
              onChange={(max_iterations) => onPatch({ max_iterations })}
            />
          </Field>
          <More node={node}>
            <JudgeModel value={node.judge_model} onPatch={onPatch} />
          </More>
        </>
      )}

      {node.type === "checkpoint" && (
        <PromptField
          label="What should it ask you?"
          rows={4}
          value={node.message ?? ""}
          references={pieces}
          onChange={(message) => onPatch({ message })}
        />
      )}

      {connectorFor !== null && (
        <ConnectorDialog
          folder={props.folder}
          servers={props.flow.meta.requires.mcp}
          onClose={() => setConnectorFor(null)}
          onAdd={(name, config) =>
            props.onAddConnector(name, config, (used) => give(connectorFor, used))
          }
        />
      )}
    </div>
  );
}

/** The settings of one thing, side by side while there is room. */
function Row(props: { children: ReactNode }) {
  return <div className="step-row">{props.children}</div>;
}

/** Which model, and how much it thinks. */
function Model(props: {
  node: { model?: string; effort?: string; mode?: string };
  onPatch: (patch: Record<string, unknown>) => void;
  of?: string;
}) {
  const whose = props.of ? ` of ${props.of}` : "";
  return (
    <>
      <ModelPicker
        label={`Model${whose}`}
        value={props.node.model}
        onChange={(model) => props.onPatch(withModel(props.node, model))}
      />
      <EffortPicker
        label={`Thinking${whose}`}
        prefix="Thinking: "
        model={props.node.model}
        value={props.node.effort}
        onChange={(effort) => props.onPatch({ effort })}
      />
    </>
  );
}

function AgentSettings(props: {
  node: AgentNode;
  skills: SkillChoice[];
  servers: McpServer[];
  pieces: string[];
  /** What the flow allows every step to use. */
  tools: string[];
  onWeb: (on: boolean) => void;
  onPatch: (patch: Record<string, unknown>) => void;
  onNewConnector: () => void;
  onFindSkill?: () => void;
  onMayChange: (app: string) => void;
}) {
  const { node, onPatch } = props;
  /** The apps of yours this step uses. */
  const apps = props.servers.flatMap((server) => {
    const app = node.mcp?.includes(server.name) ? appOf(server.config) : null;
    return app ? [{ name: server.name, app }] : [];
  });
  const mayChange = (name: string, app: string, on: boolean) => {
    const others = (node.may_change ?? []).filter((other) => other !== name);
    const next = on ? [...others, name] : others;
    onPatch({ may_change: next.length > 0 ? next : undefined });
    if (on) props.onMayChange(app);
  };
  const mode: StepMode = node.mode ?? "safe";
  const web = groupState(props.tools, "web");

  return (
    <>
      <PromptField
        label="What should it do?"
        value={node.prompt}
        references={props.pieces}
        hint={
          onlyAnswers(node.prompt)
            ? "It is handed an earlier answer and nothing else. Say above it what to do with it."
            : undefined
        }
        onChange={(prompt) => onPatch({ prompt })}
      />
      <span className="label">Model</span>
      <ModelPicker
        label="Model"
        value={node.model}
        onChange={(model) => onPatch(withModel(node, model))}
      />

      <span className="label">
        Capabilities <span className="optional">(Optional)</span>
      </span>
      <Extras
        choices={props.skills}
        skills={node.skills ?? []}
        onSkills={(skills) => onPatch({ skills })}
        servers={props.servers}
        connectors={node.mcp ?? []}
        onConnectors={(mcp) => onPatch({ mcp })}
        onNewConnector={props.onNewConnector}
        onFindSkill={props.onFindSkill}
      />
      <div className="toggles">
        <Switch
          label="Use the web"
          hint={
            web === "limited"
              ? `Limited to ${groupTools(props.tools, "web").join(", ")}.`
              : "Search the web for information. Counts for every step."
          }
          checked={web !== "off"}
          onChange={props.onWeb}
        />
        <Switch
          label="Ask for approval"
          hint="Shows its plan and waits for your yes before it acts."
          checked={mode === "plan"}
          onChange={(on) => onPatch({ mode: on ? "plan" : undefined })}
        />
        <Switch
          label="Let this step use helper agents (costs more)"
          hint={
            mode === "auto"
              ? "Auto steps can already start helpers."
              : "For many small jobs at once, like checking every file. You see each helper on the canvas."
          }
          checked={mode === "auto" || (node.helpers ?? false)}
          disabled={mode === "auto"}
          onChange={(helpers) => onPatch({ helpers: helpers || undefined })}
        />
        {apps.map(({ name, app }) => (
          <Switch
            key={name}
            label={`May change data in ${name}`}
            hint="Without this the step only reads. You can undo what a run changed."
            checked={node.may_change?.includes(name) ?? false}
            onChange={(on) => mayChange(name, app, on)}
          />
        ))}
      </div>
      {mode === "auto" && (
        <p className="bad mt-2">
          Auto is on. {MODE_HINTS.auto}{" "}
          <button type="button" className="link" onClick={() => onPatch({ mode: undefined })}>
            Turn off
          </button>
        </p>
      )}
      {node.browser && <p className="bad mt-2">Uses your browser, signed in as you.</p>}

      <More node={node}>
        <span className="label">How much it thinks</span>
        <EffortPicker
          label="Thinking"
          model={node.model}
          value={node.effort}
          onChange={(effort) => onPatch({ effort })}
        />
        <Switch
          label="Auto mode"
          danger
          hint={MODE_HINTS.auto}
          checked={mode === "auto"}
          disabled={!supportsAuto(node.model)}
          onChange={(on) => onPatch({ mode: on ? "auto" : undefined })}
        />
        <Switch
          label="Use my browser"
          danger
          hint="It can open pages, click and type in your Chrome, signed in as you."
          checked={node.browser ?? false}
          onChange={(browser) => onPatch({ browser: browser || undefined })}
        />
        <Field label="Spending limit for this step, in dollars" hint="Empty means no limit.">
          <NumberField
            label="Spending limit for this step, in dollars"
            value={node.budget_usd}
            min={0.01}
            step={0.05}
            optional
            onChange={(budget_usd) => onPatch({ budget_usd })}
          />
        </Field>
      </More>
    </>
  );
}

function More(props: { node: FlowNode; children: ReactNode }) {
  const set = moreSummary(props.node);
  return (
    <details className="more drawer mt-3">
      <summary>
        <ChevronUp size={18} className="drawer-turn" aria-hidden="true" />
        <span className="grow">
          Advanced options
          {set.length > 0 && <span className="hint"> ({set.join(", ")})</span>}
        </span>
        <ChevronRight size={18} aria-hidden="true" />
      </summary>
      <div className="drawer-body">{props.children}</div>
    </details>
  );
}

function JudgeModel(props: {
  value: string | undefined;
  onPatch: (patch: Record<string, unknown>) => void;
}) {
  return (
    <>
      <span className="label">Judge model</span>
      <ModelPicker
        label="Judge model"
        unset="Haiku"
        value={props.value}
        onChange={(judge_model) => props.onPatch({ judge_model })}
      />
      <span className="hint block">Decides whether to stop. Haiku is enough for most.</span>
    </>
  );
}

function DebateSettings(props: {
  node: DebateNode;
  skills: SkillChoice[];
  servers: McpServer[];
  pieces: string[];
  onPatch: (patch: Record<string, unknown>) => void;
  /** For the speaker at this place. */
  onNewConnector: (speaker: number) => void;
}) {
  const { node, onPatch } = props;
  const change = (at: number, patch: Partial<Participant>) =>
    onPatch({
      participants: node.participants.map((p, i) => (i === at ? clean({ ...p, ...patch }) : p)),
    });

  return (
    <>
      <PromptField
        label="Question to debate"
        rows={4}
        value={node.prompt ?? ""}
        references={props.pieces}
        onChange={(prompt) => onPatch({ prompt })}
        hint="Left empty, they debate what the step before them said."
      />
      <span className="label">Who takes part</span>
      <ul className="grid gap-2">
        {node.participants.map((participant, at) => {
          const who = `speaker ${at + 1}`;
          return (
            <li key={at} className="card speaker">
              <Row>
                <Model node={participant} of={who} onPatch={(patch) => change(at, patch)} />
              </Row>
              <div className="step-head mt-2">
                <MessageSquare size={16} aria-hidden="true" />
                <input
                  className="field grow"
                  aria-label={`Role of ${who}`}
                  placeholder={`Role, such as "argue against"`}
                  value={participant.role ?? ""}
                  onChange={(e) => change(at, { role: e.target.value })}
                />
                {node.participants.length > 2 && (
                  <IconButton
                    label={`Remove ${who}, ${modelName(participant.model)}`}
                    icon={<X size={16} aria-hidden="true" />}
                    onClick={() =>
                      onPatch({ participants: node.participants.filter((_, i) => i !== at) })
                    }
                  />
                )}
              </div>
              <Extras
                of={who}
                choices={props.skills}
                skills={participant.skills ?? []}
                onSkills={(skills) => change(at, { skills })}
                servers={props.servers}
                connectors={participant.mcp ?? []}
                onConnectors={(mcp) => change(at, { mcp })}
                onNewConnector={() => props.onNewConnector(at)}
              />
            </li>
          );
        })}
      </ul>
      {node.participants.length < 8 && (
        <button
          type="button"
          className="btn btn-small mt-2"
          onClick={() => onPatch({ participants: [...node.participants, { model: "haiku" }] })}
        >
          Add a speaker
        </button>
      )}
      <span className="label">Stop</span>
      <Picker
        label="Stop"
        value={node.stop}
        onChange={(stop) => onPatch({ stop })}
        options={[
          { value: "agreement", label: "As soon as they agree" },
          { value: "rounds", label: "After all the rounds" },
        ]}
      />
      <Field label="Rounds at most">
        <NumberField
          label="Rounds at most"
          value={node.max_rounds}
          min={1}
          max={20}
          step={1}
          onChange={(max_rounds) => onPatch({ max_rounds })}
        />
      </Field>
      <More node={node}>
        <JudgeModel value={node.judge_model} onPatch={onPatch} />
      </More>
    </>
  );
}

/** Rust refuses empty lists no more than missing ones, but the file reads better without. */
function clean(participant: Participant): Participant {
  return Object.fromEntries(
    Object.entries(participant).filter(
      ([, value]) =>
        value !== undefined && value !== "" && !(Array.isArray(value) && value.length === 0),
    ),
  );
}
