import { Tabs } from "@base-ui/react/tabs";
import { useEffect, useState } from "react";
import { api, type Example, type Favorite } from "../api";
import { STEP_ABOUT, STEP_NAMES } from "../flow/labels";
import { PRESETS, type Preset, type PresetId } from "../flow/presets";
import type { Flow, NodeType } from "../flow/types";
import {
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

/** The steps that shape a flow, beyond one piece of work and a pause. */
const SHAPES: NodeType[] = ["split", "debate", "merge", "loop"];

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
}

export function Cards({ cards }: { cards: Card[] }) {
  return (
    <ul>
      {cards.map(({ key, name, about, icon: Icon, tone, featured, pick }) => (
        <li key={key}>
          <button type="button" className="preset" data-featured={featured || undefined} onClick={pick}>
            <span className="badge" data-tone={tone}>
              <Icon size={18} aria-hidden="true" />
            </span>
            <span className="min-w-0">
              <span className="preset-name">{name}</span>
              <span className="hint">{about}</span>
            </span>
            <ChevronRight size={16} aria-hidden="true" />
          </button>
        </li>
      ))}
    </ul>
  );
}

/** The ready-made steps and the ones that shape a flow, as cards. */
export function stepCards(
  onPreset: (preset: Preset) => void,
  onAdd: (type: NodeType) => void,
  onAddFlow: () => void,
) {
  const popular: Card[] = PRESETS.map((preset, at) => {
    const [icon, tone] = CARDS[preset.id];
    return { ...preset, key: preset.id, icon, tone, featured: at === 0, pick: () => onPreset(preset) };
  });
  const advanced: Card[] = SHAPES.map((type) => ({
    key: type,
    name: STEP_NAMES[type],
    about: STEP_ABOUT[type],
    icon: STEP_ICONS[type],
    tone: STEP_TONES[type],
    pick: () => onAdd(type),
  }));
  // A whole flow as one card is chosen from a list, not made empty.
  advanced.push({
    key: "flow",
    name: STEP_NAMES.flow,
    about: STEP_ABOUT.flow,
    icon: STEP_ICONS.flow,
    tone: STEP_TONES.flow,
    pick: onAddFlow,
  });
  return { popular, advanced };
}

/** The cards whose name or line holds what was typed. */
export const sought = (cards: Card[], wanted: string) =>
  cards.filter(({ name, about }) => `${name} ${about}`.toLowerCase().includes(wanted));

export function Palette({ onPreset, onAdd, onAddFlow, onTemplate, onFold, favorites, onFavorite }: Props) {
  const [tab, setTab] = useState("popular");
  const [wanted, setWanted] = useState("");
  const [examples, setExamples] = useState<Example[]>([]);
  useEffect(() => {
    api.examples().then(setExamples, () => setExamples([]));
  }, []);

  const { popular, advanced } = stepCards(onPreset, onAdd, onAddFlow);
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
  const found = sought([...popular, ...advanced, ...starred, ...templates], typed);
  const mac = navigator.platform.startsWith("Mac");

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
            type="search"
            aria-label="Search steps"
            placeholder="Search"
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
        ) : (
          <Tabs.Root value={tab} onValueChange={setTab}>
            <Tabs.List className="tabs my-2" aria-label="Kinds of steps">
              <Tabs.Tab value="popular">Popular</Tabs.Tab>
              <Tabs.Tab value="advanced">Advanced</Tabs.Tab>
              <Tabs.Tab value="templates">Templates</Tabs.Tab>
            </Tabs.List>
            <Tabs.Panel value="popular">
              <Cards cards={popular} />
            </Tabs.Panel>
            <Tabs.Panel value="advanced">
              <Cards cards={advanced} />
            </Tabs.Panel>
            <Tabs.Panel value="templates">
              {starred.length > 0 && (
                <>
                  <h3 className="side-sub">Your favorites</h3>
                  <Cards cards={starred} />
                  <h3 className="side-sub">Ready-made</h3>
                </>
              )}
              <p className="hint mb-2">Ready-made flows. You read one before it opens.</p>
              <Cards cards={templates} />
            </Tabs.Panel>
          </Tabs.Root>
        )}

        {tab !== "templates" && !typed && (
          <div className="card ideas">
            <strong>Need ideas?</strong>
            <p className="hint">See flows that already work.</p>
            <button type="button" className="btn btn-small mt-1" onClick={() => setTab("templates")}>
              See templates
            </button>
          </div>
        )}
        <p className="hint mt-2">A new step is connected after the selected one.</p>
      </div>
      <Waves />
    </nav>
  );
}
