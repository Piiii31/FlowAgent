import { Tabs } from "@base-ui/react/tabs";
import { useEffect, useRef, useState } from "react";
import { api, type Example, type Favorite } from "../api";
import { STEP_ABOUT, STEP_NAMES } from "../flow/labels";
import { PRESETS, type Preset, type PresetId } from "../flow/presets";
import type { Flow, NodeType } from "../flow/types";
import {
  ChevronDown,
  ChevronRight,
  CodeDuo as Code,
  FileTextDuo as FileText,
  FilesDuo as Files,
  GlobeDuo as Globe,
  PanelLeftClose,
  Search,
  ShieldCheckDuo as ShieldCheck,
  SparkleDuo as Sparkle,
  SplitDuo as Split,
  StarDuo as Star,
  type IconType,
} from "./icons";
import { IconButton } from "./kit/IconButton";
import { STEP_ICONS, STEP_TONES } from "./stepIcons";
import { Waves } from "./Waves";

const CARDS: Record<PresetId, [IconType, "rose" | "lime" | "amber"]> = {
  assistant: [Sparkle, "lime"],
  code: [Code, "rose"],
  search: [Globe, "lime"],
  files: [Files, "amber"],
  parallel: [Split, "rose"],
  approval: [ShieldCheck, "amber"],
};

/** Where each kind of step is listed. */
export type StepGroupId = "ai" | "tools" | "flow";

export const GROUP_TITLES: Record<StepGroupId, string> = {
  ai: "AI steps",
  tools: "Tools & connectors",
  flow: "Flow control",
};

/** The short name of each group, for the tabs. */
export const GROUP_TABS: Record<StepGroupId, string> = { ai: "AI", tools: "Tools", flow: "Flow" };

export interface StepGroup {
  id: StepGroupId;
  title: string;
  cards: Card[];
}

export interface Card {
  key: string;
  name: string;
  about: string;
  icon: IconType;
  tone: "rose" | "lime" | "amber";
  featured?: boolean;
  pick: () => void;
}

interface Props {
  onPreset: (preset: Preset) => void;
  onAdd: (type: NodeType) => void;
  /** Opens a ready-made flow, which is read first like any other. */
  onTemplate: (flow: Flow) => void;
  /** Asks which flow to add as one step. */
  onAddFlow: () => void;
  /** Folds the list away. */
  onFold: () => void;
  /** The flows the person starred, and what opening one does. */
  favorites: Favorite[];
  onFavorite: (id: string) => void;
  /** Step cards that came with a flow or were made, by group. */
  extra?: Partial<Record<StepGroupId, Card[]>>;
}

export function Cards({ cards, dense }: { cards: Card[]; dense?: boolean }) {
  return (
    <ul>
      {cards.map(({ key, name, about, icon: Icon, tone, featured, pick }) => (
        <li key={key}>
          <button
            type="button"
            className="preset"
            data-featured={featured || undefined}
            data-dense={dense || undefined}
            title={dense ? about : undefined}
            onClick={pick}
          >
            <span className="badge" data-tone={tone}>
              <Icon size={dense ? 16 : 18} aria-hidden="true" />
            </span>
            <span className="min-w-0">
              <span className="preset-name">{name}</span>
              <span className={dense ? "sr-only" : "hint"}>{about}</span>
            </span>
            {!dense && <ChevronRight size={16} aria-hidden="true" />}
          </button>
        </li>
      ))}
    </ul>
  );
}

/** The steps that can be added, in the three groups they are listed under.
 *  `extra` are steps that came with a flow or were made, by group. */
export function stepGroups(
  onPreset: (preset: Preset) => void,
  onAdd: (type: NodeType) => void,
  onAddFlow: () => void,
  extra: Partial<Record<StepGroupId, Card[]>> = {},
): StepGroup[] {
  const preset = (id: PresetId, featured = false): Card => {
    const made = PRESETS.find((each) => each.id === id) as Preset;
    const [icon, tone] = CARDS[id];
    return { ...made, key: id, icon, tone, featured, pick: () => onPreset(made) };
  };
  const type = (kind: NodeType): Card => ({
    key: kind,
    name: STEP_NAMES[kind],
    about: STEP_ABOUT[kind],
    icon: STEP_ICONS[kind],
    tone: STEP_TONES[kind],
    pick: () => onAdd(kind),
  });
  // A whole flow as one card is chosen from a list, not made empty.
  const flow: Card = { ...type("flow"), pick: onAddFlow };
  const cards: Record<StepGroupId, Card[]> = {
    ai: [preset("assistant", true), preset("code"), type("debate"), ...(extra.ai ?? [])],
    tools: [preset("search"), preset("files"), ...(extra.tools ?? [])],
    flow: [
      preset("parallel"),
      type("split"),
      type("merge"),
      type("loop"),
      preset("approval"),
      type("output"),
      flow,
      ...(extra.flow ?? []),
    ],
  };
  return (Object.keys(cards) as StepGroupId[]).map((id) => ({ id, title: GROUP_TITLES[id], cards: cards[id] }));
}

/** The cards whose name or line holds what was typed. */
export const sought = (cards: Card[], wanted: string) =>
  cards.filter(({ name, about }) => `${name} ${about}`.toLowerCase().includes(wanted));

/** A heading that folds its list of steps away, and opens it again. */
function Section({ group, open, onToggle }: { group: StepGroup; open: boolean; onToggle: () => void }) {
  return (
    <section className="step-group" data-open={open || undefined}>
      <h3 className="step-group-head">
        <button type="button" aria-expanded={open} aria-controls={`group-${group.id}`} onClick={onToggle}>
          <span>{group.title}</span>
          <ChevronDown size={16} aria-hidden="true" />
        </button>
      </h3>
      <div id={`group-${group.id}`} hidden={!open}>
        <Cards cards={group.cards} dense />
      </div>
    </section>
  );
}

export function Palette({ onPreset, onAdd, onAddFlow, onTemplate, onFold, favorites, onFavorite, extra }: Props) {
  const [tab, setTab] = useState("all");
  const [wanted, setWanted] = useState("");
  const [templatesOpen, setTemplatesOpen] = useState(false);
  const [folded, setFolded] = useState<StepGroupId[]>([]);
  const [examples, setExamples] = useState<Example[]>([]);
  const search = useRef<HTMLInputElement>(null);
  // Ctrl+K (⌘K on a Mac) goes to the search, while the list is showing.
  useEffect(() => {
    const go = (event: KeyboardEvent) => {
      const box = search.current;
      if (!box || box.closest("[inert]") || event.key.toLowerCase() !== "k" || !(event.ctrlKey || event.metaKey)) return;
      event.preventDefault();
      box.focus();
      box.select();
    };
    window.addEventListener("keydown", go);
    return () => window.removeEventListener("keydown", go);
  }, []);
  useEffect(() => {
    api.examples().then(setExamples, () => setExamples([]));
  }, []);

  const groups = stepGroups(onPreset, onAdd, onAddFlow, extra);
  const templates: Card[] = examples.map(({ id, flow }) => ({
    key: `template-${id}`,
    name: flow.meta.name,
    about: flow.meta.description,
    icon: FileText,
    tone: "lime",
    pick: () => onTemplate(flow),
  }));

  const starred: Card[] = favorites.map((favorite) => ({
    key: `favorite-${favorite.id}`,
    name: favorite.name,
    about: favorite.description || `${favorite.steps} ${favorite.steps === 1 ? "step" : "steps"}`,
    icon: Star,
    tone: "amber",
    pick: () => onFavorite(favorite.id),
  }));

  const typed = wanted.trim().toLowerCase();
  const found = sought([...groups.flatMap((group) => group.cards), ...starred, ...templates], typed);
  const mac = navigator.platform.startsWith("Mac");
  const shown = tab === "all" ? groups : groups.filter((group) => group.id === tab);
  const toggle = (id: StepGroupId) =>
    setFolded((now) => (now.includes(id) ? now.filter((each) => each !== id) : [...now, id]));

  return (
    <nav className="palette panel" aria-label="Add a step">
      <div className="side-scroll">
        <div className="side-head">
          <h2 className="side-title">Add a step</h2>
          <IconButton
            label="Hide the list of steps"
            icon={<PanelLeftClose size={18} aria-hidden="true" />}
            onClick={onFold}
          />
        </div>
        <div className="search">
          <Search size={16} aria-hidden="true" />
          <input
            ref={search}
            type="search"
            aria-label="Search steps"
            placeholder="Search for a step…"
            value={wanted}
            onChange={(e) => setWanted(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && typed && found[0]) found[0].pick();
              if (e.key === "Escape") setWanted("");
            }}
          />
          <kbd>{mac ? "⌘K" : "Ctrl K"}</kbd>
        </div>

        {typed ? (
          <div className="mt-3">
            <p className="sr-only" role="status">
              {found.length} found
            </p>
            <Cards cards={found} />
            {found.length === 0 && <p className="hint">Nothing here is called that.</p>}
          </div>
        ) : templatesOpen ? (
          <div className="mt-3">
            <button type="button" className="btn btn-small btn-quiet" onClick={() => setTemplatesOpen(false)}>
              <ChevronRight size={14} aria-hidden="true" className="flip" />
              All steps
            </button>
            {starred.length > 0 && (
              <>
                <h3 className="side-sub">Your favorites</h3>
                <Cards cards={starred} />
                <h3 className="side-sub">Ready-made</h3>
              </>
            )}
            <p className="hint mb-2">Ready-made flows. You read one before it opens.</p>
            <Cards cards={templates} />
          </div>
        ) : (
          <>
            <Tabs.Root value={tab} onValueChange={setTab}>
              <Tabs.List className="tabs my-2" aria-label="Kinds of steps">
                <Tabs.Tab value="all">All</Tabs.Tab>
                {groups.map((group) => (
                  <Tabs.Tab key={group.id} value={group.id}>
                    {GROUP_TABS[group.id]}
                  </Tabs.Tab>
                ))}
              </Tabs.List>
            </Tabs.Root>
            {shown.map((group) => (
              <Section
                key={group.id}
                group={group}
                open={!folded.includes(group.id)}
                onToggle={() => toggle(group.id)}
              />
            ))}
            <div className="card ideas">
              <strong>Templates</strong>
              <p className="hint">Explore ready-to-use flows.</p>
              <button type="button" className="btn btn-small mt-1" onClick={() => setTemplatesOpen(true)}>
                Browse templates
                <ChevronRight size={14} aria-hidden="true" />
              </button>
            </div>
          </>
        )}
        <p className="hint mt-2">A new step is connected after the selected one. Missing a kind of step? Ask the AI for it in the Agent tab: it can make a card of its own, and the card travels with the flow.</p>
      </div>
      <Waves />
    </nav>
  );
}
