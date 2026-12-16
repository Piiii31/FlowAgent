import { useEffect, useRef, useState } from "react";
import { api, type CreateOptions, type PlanView } from "../api";
import { money } from "../flow/form";
import { validEffort } from "../flow/models";
import { defaultTicks, pickKey, planSteps, riskyTicked, ticked, type PlanStep } from "../flow/plan";
import { permissionSentence, POWERFUL } from "../flow/permissions";
import { risks } from "../flow/risks";
import { defaultToolTicks, tickedTools, toolKey, unusualTicked } from "../flow/tools";
import type { Flow, McpServer } from "../flow/types";
import { NameArt } from "./art";
import { ConnectorChips } from "./ConnectorChips";
import { Dialog } from "./Dialog";
import { Check, EffortSelect, ModelSelect } from "./fields";
import { Brain, Cpu, Globe, Users } from "./icons";
import { Switch } from "./kit/controls";
import { MODE_ICONS, MODE_NAMES } from "./modes";
import { STEP_ICONS } from "./stepIcons";
import { ToolOffer } from "./ToolOffer";

const REMEMBERED = "flowagent.create";
const FIRST: CreateOptions = {
  model: "opus",
  effort: "high",
  chrome: false,
  folder: false,
  web: false,
  userSettings: false,
};

function remembered(): CreateOptions {
  try {
    return { ...FIRST, ...JSON.parse(localStorage.getItem(REMEMBERED) ?? "{}") };
  } catch {
    return FIRST;
  }
}

/**
 * Describe a flow; read Claude's plan, change it, and approve it. Nothing is
 * installed or run before you approve.
 */
export function CreateDialog(props: {
  folder: string;
  /** Whether opening a new flow would throw away unsaved changes. */
  discards: boolean;
  /** Already described and chosen elsewhere: planning starts at once. */
  start?: { description: string; connectors: McpServer[] };
  onCancel: () => void;
  onFlow: (flow: Flow, notes: string[]) => void;
}) {
  const [description, setDescription] = useState(props.start?.description ?? "");
  const [connectors, setConnectors] = useState<McpServer[]>(props.start?.connectors ?? []);
  const [change, setChange] = useState("");
  const [options, setOptions] = useState(remembered);
  const [view, setView] = useState<PlanView | null>(null);
  const [ticks, setTicks] = useState<Set<string>>(new Set());
  const [agreed, setAgreed] = useState(false);
  const [toolTicks, setToolTicks] = useState<Set<string>>(new Set());
  const [unusualAgreed, setUnusualAgreed] = useState(false);
  /** What adding a program is doing, while it is added. */
  const [adding, setAdding] = useState("");
  const [busy, setBusy] = useState<"planning" | "installing" | null>(null);
  const [doing, setDoing] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  // The answer can arrive after the dialog was closed.
  const open = useRef(true);
  const planning = useRef(false);

  useEffect(() => {
    open.current = true;
    const listening = api.onCreateProgress((line) =>
      setDoing((lines) => (lines.at(-1) === line ? lines : [...lines, line])),
    );
    const adds = api.onToolProgress(({ tool, line }) => setAdding(`${tool}: ${line}`));
    return () => {
      open.current = false;
      if (planning.current) void api.createCancel();
      void listening.then((stop) => stop());
      void adds.then((stop) => stop());
    };
  }, []);

  const set = (patch: Partial<CreateOptions>) => {
    const next = { ...options, ...patch };
    setOptions(next);
    localStorage.setItem(REMEMBERED, JSON.stringify(next));
  };

  const plan = async (message: string, restart: boolean) => {
    setBusy("planning");
    planning.current = true;
    setDoing([]);
    setError(null);
    try {
      const planned = await api.createPropose({ message, restart, options, folder: props.folder, connectors });
      if (!open.current) return;
      setView(planned);
      setTicks(defaultTicks(planned));
      setToolTicks(defaultToolTicks(planned));
      setAgreed(false);
      setUnusualAgreed(false);
      setChange("");
    } catch (e) {
      if (open.current && String(e) !== "stopped") setError(String(e));
    } finally {
      planning.current = false;
      if (open.current) setBusy(null);
    }
  };

  // What was typed on the empty canvas is planned without another press. It
  // starts a moment later: the development build mounts every dialog twice, and
  // closing the first one stops whatever it was planning.
  useEffect(() => {
    const start = props.start;
    if (!start || !props.folder) return;
    const soon = setTimeout(() => void plan(start.description, true));
    return () => clearTimeout(soon);
  }, []);

  const approve = async () => {
    if (!view) return;
    setBusy("installing");
    setError(null);
    setAdding("");
    try {
      const approved = await api.createApprove(
        ticked(view, ticks),
        tickedTools(view, toolTicks),
        agreed,
        unusualAgreed,
      );
      if (open.current) props.onFlow(approved.flow, approved.notes);
    } catch (e) {
      if (!open.current) return;
      setError(String(e));
      setBusy(null);
    }
  };

  const risky = view ? riskyTicked(view, ticks) : false;
  const unusual = view ? unusualTicked(view, toolTicks) : false;

  const settings = (
    <>
      <div className="mt-2 grid grid-cols-2 gap-2">
        <label className="pick">
          <Cpu size={16} aria-hidden="true" />
          <ModelSelect
            label="Claude's model for planning"
            unset={null}
            value={options.model}
            onChange={(model) => set({ model, effort: validEffort(model, options.effort) ?? "high" })}
          />
        </label>
        <label className="pick">
          <Brain size={16} aria-hidden="true" />
          <EffortSelect
            label="How much Claude thinks while planning"
            unset={null}
            model={options.model}
            value={options.effort}
            onChange={(effort) => set({ effort })}
          />
        </label>
      </div>
      <Switch
        label="Use my Chrome"
        hint="Claude may open and read pages. It does not click or type."
        checked={options.chrome}
        onChange={(chrome) => set({ chrome })}
      />
      <Switch
        label="Look in my folder"
        checked={options.folder}
        onChange={(folder) => set({ folder })}
      />
      <Switch label="Search the web" checked={options.web} onChange={(web) => set({ web })} />
      <details className="more">
        <summary>More</summary>
        <Check
          checked={options.userSettings}
          onChange={(userSettings) => set({ userSettings })}
          label="Use my own Claude Code settings"
        />
      </details>
    </>
  );

  const working = busy === "planning" && (
    <div className="mt-3" role="status">
      {doing.slice(-4).map((line, at, all) => (
        <p key={`${line}${at}`} className={at === all.length - 1 ? "font-semibold" : "hint"}>
          {line}
        </p>
      ))}
      {doing.length === 0 && <p className="font-semibold">Starting Claude</p>}
      <button type="button" className="btn btn-small mt-1" onClick={() => void api.createCancel()}>
        Stop
      </button>
      <p className="hint mt-1">A large plan can take several minutes.</p>
    </div>
  );

  if (!view) {
    return (
      <Dialog
        title="Create with Claude"
        onClose={props.onCancel}
        actions={
          <>
            <button type="button" className="btn" onClick={props.onCancel}>
              Cancel
            </button>
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy !== null || !description.trim() || !props.folder}
              onClick={() => void plan(description, true)}
            >
              Plan it
            </button>
          </>
        }
      >
        {error && <p className="bad selectable mb-2">{error}</p>}
        <textarea
          className="field"
          aria-label="What should the flow do?"
          placeholder="Take a topic, have two agents research it from different sides, let a judge decide, then write me a short email with the verdict."
          rows={5}
          autoFocus
          value={description}
          disabled={busy !== null}
          onChange={(e) => setDescription(e.target.value)}
        />
        <ConnectorChips folder={props.folder} chosen={connectors} onChange={setConnectors} disabled={busy !== null} />
        <p className="hint mt-2">
          Claude plans the steps, picks a model and thinking for each, and reads skills and ready-made
          programs on GitHub for those that need one. You read the plan before anything is installed or run.
        </p>
        {busy === null ? settings : working}
      </Dialog>
    );
  }

  const rows = planSteps(view.flow.graph);
  const found = view.description;
  return (
    <Dialog
      title={view.flow.meta.name}
      // A plan cost time and money: Escape must not throw it away.
      actions={
        <>
          <button type="button" className="btn" onClick={props.onCancel}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy !== null || (risky && !agreed) || (unusual && !unusualAgreed)}
            onClick={() => void approve()}
          >
            {busy === "installing" ? "Installing" : props.discards ? "Discard changes and open" : "Approve and open"}
          </button>
        </>
      }
    >
      {busy === "installing" && adding && (
        <p className="hint selectable" role="status">
          {adding}
        </p>
      )}
      <p className="selectable">{view.summary}</p>
      {view.problems.length > 0 && (
        <ul className="warn selectable mt-2">
          {view.problems.map((problem) => (
            <li key={problem}>{problem}</li>
          ))}
        </ul>
      )}

      <h3 className="mt-3 font-extrabold">Steps</h3>
      <ul>
        {rows.map((row) => (
          <Step
            key={row.id}
            row={row}
            view={view}
            ticks={ticks}
            onTicks={setTicks}
            toolTicks={toolTicks}
            onToolTicks={setToolTicks}
          />
        ))}
      </ul>

      <h3 className="mt-3 font-extrabold">What it is allowed to do</h3>
      {found.permissions.length === 0 ? (
        <p className="hint">{permissionSentence([], risks(found).length > 0)}</p>
      ) : (
        <ul>
          {found.permissions.map((tool) => (
            <li key={tool}>
              <code className="mono">{tool}</code>
              {POWERFUL.test(tool) && <span className="text-fail"> can change files or run commands</span>}
            </li>
          ))}
        </ul>
      )}
      {risks(found).map((line) => (
        <p key={line} className="bad mt-1">
          {line}
        </p>
      ))}
      {rows.some((row) => row.helpers) && (
        <p className="hint mt-1">A step that may use helpers can start agents of its own. That costs more.</p>
      )}
      {connectors.length > 0 && (
        <p className="hint mt-1">
          It can talk to: {connectors.map((server) => server.name).join(", ")}. A step that uses one can use all of
          its tools.
        </p>
      )}
      {found.inputs.length > 0 && (
        <p className="hint mt-1">
          It will ask you for: {found.inputs.map((input) => input.label).join(", ")}.
        </p>
      )}
      <p className="hint mt-1">This plan cost {money(view.cost_usd)} so far.</p>

      {risky && (
        <Check
          checked={agreed}
          onChange={setAgreed}
          label="I have read what the risky skills do and I want them installed"
        />
      )}
      {unusual && (
        <Check
          checked={unusualAgreed}
          onChange={setUnusualAgreed}
          label="I have read the unusual setup lines and I want them run"
        />
      )}

      <div className="mt-3">
        {error && <p className="bad selectable mb-2">{error}</p>}
        <textarea
          className="field"
          aria-label="What should change?"
          placeholder="Say what to change, for example: use a cheaper model for the research"
          rows={2}
          value={change}
          disabled={busy !== null}
          onChange={(e) => setChange(e.target.value)}
        />
        {busy === "planning" ? (
          working
        ) : (
          <div className="mt-1 flex gap-2">
            <button
              type="button"
              className="btn btn-small"
              disabled={busy !== null || !change.trim()}
              onClick={() => void plan(change, false)}
            >
              Change the plan
            </button>
            <button
              type="button"
              className="btn btn-small btn-quiet"
              disabled={busy !== null}
              onClick={() => (setView(null), setError(null))}
            >
              Start over
            </button>
          </div>
        )}
      </div>
    </Dialog>
  );
}

function Step(props: {
  row: PlanStep;
  view: PlanView;
  ticks: Set<string>;
  onTicks: (ticks: Set<string>) => void;
  toolTicks: Set<string>;
  onToolTicks: (ticks: Set<string>) => void;
}) {
  const { row, view, ticks, toolTicks } = props;
  const tools = view.tools.filter((tool) => tool.step === row.id);
  const Icon = STEP_ICONS[row.type];
  const Mode = MODE_ICONS[row.mode];
  const picks = view.picks.filter((pick) => pick.step === row.id);

  const tick = (key: string, on: boolean) => {
    const next = new Set(ticks);
    if (on) next.add(key);
    else next.delete(key);
    props.onTicks(next);
  };
  const tickTool = (key: string, on: boolean) => {
    const next = new Set(toolTicks);
    if (on) next.add(key);
    else next.delete(key);
    props.onToolTicks(next);
  };

  return (
    <li className="plan-step" style={{ marginLeft: row.depth * 20 }}>
      <div className="flex flex-wrap items-center gap-2">
        <Icon size={16} aria-hidden="true" />
        <strong>{row.id}</strong>
        <span className="hint">{row.who}</span>
        {row.type === "agent" && (
          <span className="tag" data-mode={row.mode}>
            <Mode size={13} aria-hidden="true" />
            {MODE_NAMES[row.mode]}
          </span>
        )}
        {row.browser && (
          <span className="tag" data-mode="auto">
            <Globe size={13} aria-hidden="true" />
            Your browser
          </span>
        )}
        {row.helpers && (
          <span className="tag">
            <Users size={13} aria-hidden="true" />
            May use helpers
          </span>
        )}
        {row.skills.map((skill) => (
          <span key={skill} className="tag">
            {skill} (installed)
          </span>
        ))}
        {row.connectors.map((name) => (
          <span key={name} className="tag">
            <NameArt name={name} plug config={props.view.flow.meta.requires.mcp.find((s) => s.name === name)?.config} />
            {name}
          </span>
        ))}
      </div>
      {picks.map((pick) => {
        const skill = view.skills.find((s) => s.id === pick.id);
        if (!skill) return null;
        const key = pickKey(pick);
        return (
          <div key={key} className="plan-skill">
            <Check
              checked={ticks.has(key)}
              onChange={(on) => tick(key, on)}
              label={`Add the skill ${skill.name}`}
              hint={pick.why}
            />
            <p className="hint selectable">
              <span className="mono">{skill.repo}</span>
              {skill.official && <span className="official ml-2">Official</span>}
              {skill.stars > 0 && <span className="ml-2">{skill.stars} stars</span>}
            </p>
            {skill.risky.length > 0 && (
              <div className="warn">
                <strong>This skill can run code on your computer.</strong>
                <ul>
                  {skill.risky.map((why) => (
                    <li key={why}>{why}</li>
                  ))}
                </ul>
              </div>
            )}
            {skill.warnings.length > 0 && (
              <div className="hint selectable">
                Worth knowing before you add it:
                <ul className="list-disc pl-5">
                  {skill.warnings.map((warning) => (
                    <li key={warning}>{warning}</li>
                  ))}
                </ul>
              </div>
            )}
            <details>
              <summary className="hint">Read it ({skill.files.length === 1 ? "1 file" : `${skill.files.length} files`})</summary>
              <pre className="mono selectable scroll-box">{skill.instructions}</pre>
              <pre className="mono selectable scroll-box">{skill.files.join("\n")}</pre>
            </details>
          </div>
        );
      })}
      {tools.map((tool) => (
        <ToolOffer
          key={toolKey(tool)}
          tool={tool}
          checked={toolTicks.has(toolKey(tool))}
          onChange={(on) => tickTool(toolKey(tool), on)}
        />
      ))}
    </li>
  );
}
