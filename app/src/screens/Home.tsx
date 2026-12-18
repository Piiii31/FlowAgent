import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { api, type Example, type Favorite, type ProviderStatus, type RunRecord } from "../api";
import type { ClaudeStatus } from "../flow/claude";
import { ago, money } from "../flow/form";
import { allNodes } from "../flow/graph";
import { runLabel } from "../flow/runs";
import { connectShown, greeting, setupProgress, setupSteps, type SetupId } from "../flow/setup";
import type { Settings } from "../flow/settings";
import type { Flow } from "../flow/types";
import { GithubMark } from "../ui/GithubMark";
import { ConnectCard } from "../ui/home/ConnectCard";
import { FlowCard } from "../ui/home/FlowCard";
import { SetupCard } from "../ui/home/SetupCard";
import {
  CircleAlert,
  CircleCheck,
  ClipboardPaste,
  FilePlusDuo as FilePlus,
  FileTextDuo as FileText,
  Folder,
  FolderOpenDuo as FolderOpen,
  LayoutTemplateDuo as LayoutTemplate,
  ShieldCheck,
  SparklesDuo as Sparkles,
  Star,
  StarDuo,
  X,
  type IconType,
} from "../ui/icons";
import { IconButton } from "../ui/kit/IconButton";
import { useStoredFlag } from "../stored";

interface Props {
  /** Claude Code's state, and what the app says when it is not ready. */
  claude: ClaudeStatus | null;
  claudeProblem: ReactNode;
  /** Whether a model other than Claude's is set up and works. */
  otherModel?: boolean;
  /** The working folder, and whether it was chosen rather than made for them. */
  folder: string;
  folderChosen: boolean;
  onPickFolder: () => void;
  /** Whether there is a GitHub token. `null` until it is known. */
  githubReady: boolean | null;
  onConnectGithub: () => void;
  favorites: Favorite[];
  onFavorite: (id: string) => void;
  onRemoveFavorite: (favorite: Favorite) => void;
  onOpenFile: () => void;
  onExample: (flow: Flow) => void;
  /** With the words typed in the box on Home, planning starts at once. */
  onCreate: (description?: string) => void;
  onCheck: () => void;
  onStartEmpty: () => void;
  onRuns: () => void;
  onSettings: () => void;
  /** Fixes Claude Code: installs it, or signs in. */
  onClaude: () => void;
  /** For the card that connects a model: the settings it saves into, and a way to tell the app what is ready. */
  settings: Settings;
  onChangeSettings: (patch: Partial<Settings>) => void;
  onProviders: (found: ProviderStatus[]) => void;
}

const count = (n: number, thing: string) => `${n} ${thing}${n === 1 ? "" : "s"}`;

const ACTIONS: { id: string; name: string; about: string; icon: IconType; tone: "lime" | "rose" | "amber" }[] = [
  { id: "new", name: "New flow", about: "Start from a blank canvas", icon: FilePlus, tone: "lime" },
  { id: "create", name: "Create with AI", about: "Say what you want", icon: Sparkles, tone: "rose" },
  { id: "open", name: "Open a file", about: "Or drop one on the window", icon: FolderOpen, tone: "amber" },
  { id: "templates", name: "Templates", about: "Ready-made flows", icon: LayoutTemplate, tone: "lime" },
];

/** What a status chip shows: something to know, and a button when it can be fixed. */
function Chip(props: { state: "ok" | "warn" | "off"; icon: ReactNode; children: ReactNode; onPress?: () => void; title?: string }) {
  const body = (
    <>
      <span className="status-icon" aria-hidden="true">
        {props.icon}
      </span>
      <span className="status-text">{props.children}</span>
    </>
  );
  return props.onPress ? (
    <button type="button" className="status-chip" data-state={props.state} title={props.title} onClick={props.onPress}>
      {body}
    </button>
  ) : (
    <span className="status-chip" data-state={props.state} title={props.title}>
      {body}
    </span>
  );
}

/** Where the app starts: what to do next, the flows worth coming back to, and what ran lately. */
export function Home(props: Props) {
  const [examples, setExamples] = useState<Example[]>([]);
  const [runs, setRuns] = useState<RunRecord[]>([]);
  const [runsKnown, setRunsKnown] = useState(false);
  const [hidden, setHidden] = useStoredFlag("flowagent.setupHidden", false);
  const [connectHidden, setConnectHidden] = useStoredFlag("flowagent.connectHidden", false);
  // Coming back to Home animates in; the first time, the launch screen is still there.
  const [coming] = useState(() => !document.getElementById("splash"));
  const [wish, setWish] = useState("");

  useEffect(() => {
    api.examples().then(setExamples, () => setExamples([]));
    api.historyList().then(
      (found) => {
        setRuns(found);
        setRunsKnown(true);
      },
      () => setRunsKnown(true),
    );
  }, []);

  const steps = setupSteps({
    claude: props.claude,
    otherModel: props.otherModel,
    folderChosen: props.folderChosen,
    github: props.githubReady,
    ran: runs.length > 0,
  });
  const progress = setupProgress(steps);
  const first = examples[0];
  const now = Date.now();
  const recent = runs.slice(0, 4);

  /** With the card on the page, go to it; without, fix Claude Code, the one thing that can be fixed from here. */
  const toConnect = () => {
    if (showConnect) document.getElementById("home-connect")?.scrollIntoView({ behavior: "smooth", block: "center" });
    else props.onClaude();
  };
  const act = (id: SetupId) => {
    if (id === "model") toConnect();
    else if (id === "folder") props.onPickFolder();
    else if (id === "github") props.onConnectGithub();
    else if (first) props.onExample(first.flow);
  };
  const press = (id: string) => {
    if (id === "new") props.onStartEmpty();
    else if (id === "create") props.onCreate();
    else if (id === "open") props.onOpenFile();
    else document.getElementById("home-templates")?.scrollIntoView({ behavior: "smooth", block: "start" });
  };

  const ask = (event: FormEvent) => {
    event.preventDefault();
    if (wish.trim()) props.onCreate(wish.trim());
  };

  const claudeOk = props.claude?.state === "ready";
  // Without Claude Code, another model that works is enough to start: say so, not "needs you".
  const otherOk = !claudeOk && props.otherModel === true;
  const showSetup = !hidden && !progress.finished;
  // A new person is shown every model they can connect, until they have run a flow or sent the card away.
  const showConnect = connectShown({
    hidden: connectHidden,
    known: runsKnown,
    checked: props.claude !== null,
    modelReady: claudeOk || otherOk,
    ran: runs.length > 0,
  });

  return (
    <main className="screen home" data-enter={coming || undefined}>
      <header className="home-top">
        <div className="home-hello">
          <h1>{greeting(new Date().getHours())}</h1>
          <p>What do you want to build today?</p>
        </div>
        <div className="home-chips" role="group" aria-label="Where things stand">
          <Chip
            state={claudeOk || otherOk ? "ok" : props.claude ? "warn" : "off"}
            icon={claudeOk || otherOk ? <CircleCheck size={15} /> : <CircleAlert size={15} />}
            onPress={claudeOk ? undefined : otherOk ? props.onSettings : toConnect}
            title={
              claudeOk
                ? "Claude Code is ready"
                : otherOk
                  ? "A model other than Claude is set up. Press to see your models in Settings."
                  : "No model is connected yet. Press to choose one."
            }
          >
            {claudeOk
              ? "Claude Code ready"
              : otherOk
                ? "Model ready"
                : props.claude
                  ? "Connect a model"
                  : "Checking your models"}
          </Chip>
          <Chip
            state={props.folderChosen ? "ok" : "off"}
            icon={<Folder size={15} />}
            onPress={props.onPickFolder}
            title={`Steps work in ${props.folder}. Press to choose another folder.`}
          >
            {props.folder.split(/[\\/]/).filter(Boolean).pop() ?? "Folder"}
          </Chip>
          <Chip
            state="off"
            icon={<ShieldCheck size={15} />}
            onPress={props.onCheck}
            title="See what works and what needs you. It costs nothing."
          >
            Check my setup
          </Chip>
          <Chip
            state={props.githubReady ? "ok" : "off"}
            icon={<GithubMark size={14} />}
            onPress={props.githubReady ? undefined : props.onConnectGithub}
            title={props.githubReady ? "GitHub is connected" : "Connect GitHub"}
          >
            {props.githubReady ? "GitHub connected" : "Connect GitHub"}
          </Chip>
        </div>
      </header>

      <form className="home-ask" onSubmit={ask} aria-label="Describe a flow">
        <label className="sr-only" htmlFor="home-wish">
          What should it do?
        </label>
        <input
          id="home-wish"
          className="field"
          value={wish}
          onChange={(e) => setWish(e.target.value)}
          placeholder="What should it do? For example: every morning, read my new emails and write me a short summary"
          autoComplete="off"
        />
        <button type="submit" className="btn btn-primary" disabled={!wish.trim()}>
          <Sparkles size={16} aria-hidden="true" /> Create
        </button>
      </form>

      {showConnect && (
        <ConnectCard
          claude={props.claude}
          settings={props.settings}
          onChange={props.onChangeSettings}
          onClaude={props.onClaude}
          onStatuses={props.onProviders}
          onHide={() => setConnectHidden(true)}
        />
      )}

      {!claudeOk && !otherOk && props.claude && !showSetup && !showConnect && props.claudeProblem}

      {showSetup && (
        <SetupCard
          steps={steps}
          done={progress.done}
          total={progress.total}
          onAct={act}
          onHide={() => setHidden(true)}
        />
      )}

      <ul className="home-actions" aria-label="Start">
        {ACTIONS.map(({ id, name, about, icon: Icon, tone }) => (
          <li key={id}>
            <button type="button" className="action-card" data-featured={id === "create" || undefined} onClick={() => press(id)}>
              <span className="badge" data-tone={tone} aria-hidden="true">
                <Icon size={19} />
              </span>
              <strong>{name}</strong>
              <span className="hint">{about}</span>
            </button>
          </li>
        ))}
      </ul>

      <section aria-labelledby="home-favorites">
        <h2 id="home-favorites">Favorites</h2>
        {props.favorites.length > 0 ? (
          <ul className="flow-grid">
            {props.favorites.map((favorite) => (
              <FlowCard
                key={favorite.id}
                name={favorite.name}
                about={favorite.description || "No description."}
                meta={count(favorite.steps, "step")}
                icon={StarDuo}
                tone="amber"
                onOpen={() => props.onFavorite(favorite.id)}
                extra={
                  <IconButton
                    label={`Take ${favorite.name} out of your favorites`}
                    icon={<X size={15} aria-hidden="true" />}
                    onClick={() => props.onRemoveFavorite(favorite)}
                  />
                }
              />
            ))}
          </ul>
        ) : (
          <p className="home-hint">
            <Star size={16} aria-hidden="true" /> Press the star beside a flow's name to keep it here.
          </p>
        )}
      </section>

      {recent.length > 0 && (
        <section aria-labelledby="home-recent">
          <div className="home-title-row">
            <h2 id="home-recent">Recent runs</h2>
            <button type="button" className="link" onClick={props.onRuns}>
              See all
            </button>
          </div>
          <ul className="recent-list">
            {recent.map((run) => (
              <li key={run.id}>
                <button type="button" className="recent-row" onClick={props.onRuns}>
                  <span className="recent-dot" data-status={run.status} aria-hidden="true" />
                  <strong>{runLabel(run)}</strong>
                  <span className="hint">
                    {run.status === "succeeded" ? "finished" : run.status === "cancelled" ? "stopped" : run.status}
                  </span>
                  <span className="hint ml-auto">{ago(run.started, now)}</span>
                  <span className="hint">{money(run.cost_usd)}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section id="home-templates" aria-labelledby="home-templates-title">
        <h2 id="home-templates-title">Templates</h2>
        <ul className="flow-grid">
          {examples.map(({ id, flow }) => (
            <FlowCard
              key={id}
              name={flow.meta.name}
              about={flow.meta.description}
              meta={[
                count(allNodes(flow.graph).length, "step"),
                flow.meta.budget_usd != null ? `${money(flow.meta.budget_usd)} at most` : "",
              ]
                .filter(Boolean)
                .join(", ")}
              icon={FileText}
              tone="lime"
              onOpen={() => props.onExample(flow)}
            />
          ))}
        </ul>
      </section>

      <p className="hint drop-hint">
        <ClipboardPaste size={16} className="shrink-0" aria-hidden="true" />
        Drop a flow file on the window, or paste one with Ctrl+V.
      </p>
    </main>
  );
}
