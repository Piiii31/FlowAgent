// Your apps as connectors of a flow: what to ask before a flow touches their
// data, and what a yes covers while you go on editing that flow. The yes itself
// is kept by FlowAgent for the flow exactly as it reads.

/** An app a flow uses, as FlowAgent describes it. */
export interface FlowApp {
  /** The name the steps call it by. */
  connector: string;
  app: string;
  /** Null when it is not on this computer. */
  name: string | null;
  hasData: boolean;
  steps: string[];
  /** The steps that may change its data. */
  changing: string[];
  /** The flow, as it reads now, was allowed to use it. */
  allowed: boolean;
  /** Where else the flow reaches, so that data could leave with it. */
  reaches: string[];
}

/** The app a connector's settings stand for: `{ "app": "crm" }`. */
export function appOf(config: unknown): string | null {
  if (typeof config !== "object" || config === null) return null;
  const { app } = config as { app?: unknown };
  return typeof app === "string" && Object.keys(config).length === 1 ? app : null;
}

/** What you agreed to for one app, in the flow that is open. */
export interface Consent {
  changing: string[];
  reaches: string[];
}
export type Consents = Record<string, Consent>;

/** One line for each step: what it does with the data. */
export const stepUses = (steps: string[], changing: string[]) =>
  steps.map((step) =>
    changing.includes(step) ? `${step} reads and may change its data` : `${step} reads its data`,
  );

const within = (some: string[], all: string[]) => some.every((one) => all.includes(one));
const both = (some: string[], more: string[]) => [...new Set([...some, ...more])];

/**
 * What has to happen before the flow can run: `quiet` apps were agreed to and
 * nothing about their use has grown, `ask` apps need a yes. One that cannot run
 * at all, being gone or empty, is in neither: the run says what is wrong.
 */
export function toAllow(apps: FlowApp[], consents: Consents) {
  const quiet: string[] = [];
  const ask: FlowApp[] = [];
  for (const used of apps) {
    if (used.allowed || used.name === null || !used.hasData) continue;
    const yes = consents[used.app];
    if (yes && within(used.changing, yes.changing) && within(used.reaches, yes.reaches))
      quiet.push(used.app);
    else ask.push(used);
  }
  return { quiet, ask };
}

/** The consents after you said yes to these. */
export function agreed(consents: Consents, apps: FlowApp[]): Consents {
  const next = { ...consents };
  for (const used of apps) {
    const before = next[used.app];
    next[used.app] = {
      changing: both(before?.changing ?? [], used.changing),
      reaches: both(before?.reaches ?? [], used.reaches),
    };
  }
  return next;
}

/** You switched on changing for a step, in an app you had already agreed to. */
export function changeAllowed(consents: Consents, app: string, step: string): Consents {
  const yes = consents[app];
  return yes
    ? { ...consents, [app]: { ...yes, changing: both(yes.changing, [step]) } }
    : consents;
}

/** "a", "a and b", "a, b and c". */
export const inWords = (all: string[]) =>
  all.length < 2 ? all.join("") : `${all.slice(0, -1).join(", ")} and ${all[all.length - 1]}`;
