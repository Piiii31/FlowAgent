import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, type ReadingChoices } from "../api";
import { DEFAULTS, type Settings as Chosen } from "../flow/settings";
import { Dialog } from "../ui/Dialog";
import { CommitText, ModelSelect, NumberField } from "../ui/fields";
import { GithubConnect } from "../ui/GithubConnect";
import { GithubMark } from "../ui/GithubMark";
import {
  Bell,
  BellDuo,
  Code,
  CodeDuo,
  Database,
  DatabaseDuo,
  Info,
  InfoDuo,
  Palette,
  PaletteDuo,
  SlidersHorizontal,
  SlidersHorizontalDuo,
  Sparkle,
  SparkleDuo,
  type IconType,
} from "../ui/icons";
import { Switch } from "../ui/kit/controls";
import { Segmented } from "../ui/kit/Segmented";
import { SectionCard, SettingRow } from "../ui/kit/SectionCard";
import { showToast } from "../ui/kit/toasts";
import { activeSection, SECTIONS } from "../ui/settingsNav";
import { ThemePicker } from "../ui/ThemePicker";
import { TokenSaver } from "../ui/TokenSaver";

interface Props {
  settings: Chosen;
  /** Where steps work, chosen or not. */
  folder: string;
  onChange: (patch: Partial<Chosen>) => void;
  onPickFolder: () => void;
  /** What the app says about Claude Code. */
  claude: ReactNode;
  onChooseClaude: () => void;
}

const say = (error: unknown) => showToast({ kind: "error", text: String(error) });

/** Reading skills is simple work, so the cheapest model does it unless told otherwise. */
function ReadingModel({ value, onChange }: { value: string | null; onChange: (model: string | null) => void }) {
  const [choices, setChoices] = useState<ReadingChoices | null>(null);

  useEffect(() => {
    api.readingModels().then(setChoices, say);
  }, []);

  const gone = value && choices && !choices.models.some((model) => model.value === value) ? value : null;
  return (
    <select
      className="field"
      aria-label="Model for reading skills"
      value={value ?? ""}
      onChange={(e) => onChange(e.target.value || null)}
    >
      <option value="">{choices ? `Automatic (${choices.automatic})` : "Automatic"}</option>
      {choices?.models.map((model) => (
        <option key={model.value} value={model.value}>
          {model.name}
        </option>
      ))}
      {gone && <option value={gone}>{gone}</option>}
    </select>
  );
}

const NAV_ICONS: Record<(typeof SECTIONS)[number]["id"], ReactNode> = {
  appearance: <Palette size={16} aria-hidden="true" />,
  defaults: <SlidersHorizontal size={16} aria-hidden="true" />,
  notifications: <Bell size={16} aria-hidden="true" />,
  claude: <Sparkle size={16} aria-hidden="true" />,
  github: <GithubMark size={15} />,
  developer: <Code size={16} aria-hidden="true" />,
  data: <Database size={16} aria-hidden="true" />,
  about: <Info size={16} aria-hidden="true" />,
};

const icon = (Icon: IconType) => <Icon size={19} aria-hidden="true" />;

export function Settings({ settings, folder, onChange, onPickFolder, claude, onChooseClaude }: Props) {
  const [version, setVersion] = useState("");
  const [asking, setAsking] = useState<"history" | "reset" | null>(null);
  const [active, setActive] = useState<string>(SECTIONS[0].id);
  const page = useRef<HTMLElement>(null);
  /** A section chosen from the list stays pointed at until the person scrolls on their own. */
  const pinned = useRef<string | null>(null);

  useEffect(() => {
    getVersion().then(setVersion, say);
  }, []);

  // The list at the side points at the section being read.
  useEffect(() => {
    const scroller = page.current;
    if (!scroller) return;
    const look = () => {
      if (pinned.current) return setActive(pinned.current);
      const base = scroller.getBoundingClientRect().top;
      const tops = SECTIONS.map(({ id }) => ({
        id,
        top: (document.getElementById(id)?.getBoundingClientRect().top ?? 0) - base,
      }));
      const atEnd = scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 4;
      setActive(activeSection(tops, atEnd && scroller.scrollTop > 0));
    };
    const free = () => {
      pinned.current = null;
    };
    look();
    scroller.addEventListener("scroll", look, { passive: true });
    for (const own of ["wheel", "touchstart", "pointerdown", "keydown"]) scroller.addEventListener(own, free, { passive: true });
    window.addEventListener("resize", look);
    return () => {
      scroller.removeEventListener("scroll", look);
      for (const own of ["wheel", "touchstart", "pointerdown", "keydown"]) scroller.removeEventListener(own, free);
      window.removeEventListener("resize", look);
    };
  }, []);

  const jump = (id: string) => {
    pinned.current = id;
    document.getElementById(id)?.scrollIntoView({ behavior: "smooth", block: "start" });
    setActive(id);
  };

  const confirm = () => {
    if (asking === "history") {
      api
        .historyClear()
        .then(() => showToast({ kind: "done", text: "Run history cleared." }), say);
    } else {
      // The welcome is for a new person, not a reset one.
      onChange({ ...DEFAULTS, welcomeDone: settings.welcomeDone });
      showToast({ kind: "done", text: "Settings are back to how they came." });
    }
    setAsking(null);
  };

  return (
    <main ref={page} className="screen settings">
      <header className="set-top">
        <h1 className="screen-title">Settings</h1>
        <p className="page-lead">Make FlowAgent yours. Every change is saved as you make it.</p>
      </header>

      <div className="set-layout">
        <nav className="set-nav" aria-label="Settings sections">
          <ul>
            {SECTIONS.map(({ id, name }) => (
              <li key={id}>
                <a
                  href={`#${id}`}
                  aria-current={active === id ? "true" : undefined}
                  onClick={(event) => {
                    event.preventDefault();
                    jump(id);
                  }}
                >
                  {NAV_ICONS[id]}
                  <span>{name}</span>
                </a>
              </li>
            ))}
          </ul>
        </nav>

        <div className="set-sections">
          <SectionCard id="appearance" title="Appearance" about="How FlowAgent looks and moves." icon={icon(PaletteDuo)} tone="rose">
            <SettingRow label="Theme" stacked>
              <ThemePicker value={settings.theme} onChange={(theme) => onChange({ theme })} />
            </SettingRow>
            <SettingRow label="Text size">
              <Segmented
                label="Text size"
                value={settings.textSize}
                options={[
                  { value: "small", label: "Small" },
                  { value: "normal", label: "Normal" },
                  { value: "large", label: "Large" },
                ]}
                onChange={(textSize) => onChange({ textSize })}
              />
            </SettingRow>
            <SettingRow label="Spacing">
              <Segmented
                label="Spacing"
                value={settings.spacing}
                options={[
                  { value: "comfortable", label: "Comfortable" },
                  { value: "compact", label: "Compact" },
                ]}
                onChange={(spacing) => onChange({ spacing })}
              />
            </SettingRow>
            <SettingRow label="Motion" hint="Slides and fades.">
              <Segmented
                label="Motion"
                value={settings.reduceMotion ? "reduced" : "system"}
                options={[
                  { value: "system", label: "Follow system" },
                  { value: "reduced", label: "Reduced" },
                ]}
                onChange={(motion) => onChange({ reduceMotion: motion === "reduced" })}
              />
            </SettingRow>
            <Switch
              label="Dot grid behind the canvas"
              checked={settings.canvasGrid}
              onChange={(canvasGrid) => onChange({ canvasGrid })}
            />
          </SectionCard>

          <SectionCard
            id="defaults"
            title="Folders and defaults"
            about="Where steps work, and what a new step starts with."
            icon={icon(SlidersHorizontalDuo)}
            tone="lime"
          >
            <SettingRow label="Working folder" hint="Steps read and write files here." stacked>
              <div className="row">
                <span className="mono selectable grow">{folder}</span>
                <button type="button" className="btn btn-small" onClick={onPickFolder}>
                  Change folder
                </button>
              </div>
            </SettingRow>
            <SettingRow label="Model for new steps" hint="Haiku is the cheapest. A step can have its own.">
              <ModelSelect
                label="Model for new steps"
                unset={null}
                value={settings.defaultModel ?? "sonnet"}
                onChange={(defaultModel) => onChange({ defaultModel })}
              />
            </SettingRow>
            <SettingRow
              label="Model for reading skills"
              hint="Used to read and judge skills found on GitHub. Automatic picks the cheapest one Claude Code offers."
            >
              <ReadingModel
                value={settings.readingModel}
                onChange={(readingModel) => onChange({ readingModel })}
              />
            </SettingRow>
            <SettingRow
              label="Spending limit for new flows"
              hint="In dollars. A run stops when it reaches the limit. Leave empty for no limit."
            >
              <NumberField
                label="Spending limit for new flows, in dollars"
                value={settings.newFlowBudgetUsd ?? undefined}
                min={0.01}
                step={0.25}
                optional
                onChange={(limit) => onChange({ newFlowBudgetUsd: limit ?? null })}
              />
            </SettingRow>
            <SettingRow
              label="Instructions for apps"
              hint="Claude follows these every time it builds or changes an app, for example: write in French, use big buttons."
              stacked
            >
              <CommitText
                label="Instructions for apps"
                rows={4}
                value={settings.appInstructions}
                onCommit={(appInstructions) => onChange({ appInstructions })}
              />
            </SettingRow>
          </SectionCard>

          <SectionCard
            id="notifications"
            title="Run notifications"
            about="How you hear that a run has ended."
            icon={icon(BellDuo)}
            tone="amber"
          >
            <Switch
              label="Tell me when a run ends"
              hint="A message slides in from the top of the window. If FlowAgent is not in front, the system shows one too."
              checked={settings.notifyWhenDone}
              onChange={(notifyWhenDone) => onChange({ notifyWhenDone })}
            />
          </SectionCard>

          <SectionCard
            id="claude"
            title="Claude Code"
            about="The program that does the work in every step."
            icon={icon(SparkleDuo)}
            tone="lime"
          >
            {claude}
            <SettingRow label="Where is claude?" stacked>
              <div className="row">
                <span className="mono selectable grow">{settings.claudePath ?? "Found automatically"}</span>
                <button type="button" className="btn btn-small" onClick={onChooseClaude}>
                  Choose file
                </button>
                {settings.claudePath && (
                  <button type="button" className="btn btn-small" onClick={() => onChange({ claudePath: null })}>
                    Find automatically
                  </button>
                )}
              </div>
            </SettingRow>
            <TokenSaver on={settings.tokenSaver} onChange={(tokenSaver) => onChange({ tokenSaver })} />
          </SectionCard>

          <SectionCard
            id="github"
            title="GitHub"
            about="Publish flows as a link, and find skills without waiting."
            icon={<GithubMark size={18} />}
            tone="lime"
          >
            <GithubConnect />
          </SectionCard>

          <SectionCard
            id="developer"
            title="Developer"
            about="The technical side of a flow."
            icon={icon(CodeDuo)}
            tone="rose"
          >
            <Switch
              label="Developer mode"
              hint="Adds the technical settings of a flow. Safety information is always shown."
              checked={settings.developerMode}
              onChange={(developerMode) => onChange({ developerMode })}
            />
          </SectionCard>

          <SectionCard
            id="data"
            title="Data"
            about="Settings, runs, favorites and schedules are kept on this computer only."
            icon={icon(DatabaseDuo)}
            tone="amber"
          >
            <SettingRow label="Data folder" hint="Where FlowAgent keeps its files.">
              <button type="button" className="btn btn-small" onClick={() => api.openDataFolder().catch(say)}>
                Open data folder
              </button>
            </SettingRow>
            <SettingRow label="Run history" hint="What past runs answered and cost.">
              <button type="button" className="btn btn-small btn-danger" onClick={() => setAsking("history")}>
                Clear run history
              </button>
            </SettingRow>
            <SettingRow label="Settings" hint="Your flows, skills and runs stay.">
              <button type="button" className="btn btn-small btn-danger" onClick={() => setAsking("reset")}>
                Reset settings
              </button>
            </SettingRow>
          </SectionCard>

          <SectionCard id="about" title="About" about="What this is." icon={icon(InfoDuo)} tone="lime">
            <p className="selectable">FlowAgent {version}. Open source under the MIT licence.</p>
            <p className="hint selectable">
              Icons: Solar by 480 Design, CC BY 4.0 (creativecommons.org/licenses/by/4.0), adapted. Brand logos belong
              to their owners. FlowAgent is not made by Anthropic.
            </p>
          </SectionCard>
        </div>
      </div>

      {asking && (
        <Dialog
          title={asking === "history" ? "Clear the run history?" : "Reset all settings?"}
          onClose={() => setAsking(null)}
          actions={
            <>
              <button type="button" className="btn" onClick={() => setAsking(null)}>
                Cancel
              </button>
              <button type="button" className="btn btn-danger" onClick={confirm}>
                {asking === "history" ? "Clear history" : "Reset settings"}
              </button>
            </>
          }
        >
          <p>
            {asking === "history"
              ? "What past runs answered and cost will be gone. This cannot be undone."
              : "Appearance, basics and developer mode go back to how they came. Your flows, skills and run history stay."}
          </p>
        </Dialog>
      )}
    </main>
  );
}
