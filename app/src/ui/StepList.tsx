import type { KeyboardEvent } from "react";
import { preview } from "../flow/labels";
import { runOrder } from "../flow/order";
import type { RunState } from "../flow/runState";
import type { Graph, StepStyle } from "../flow/types";
import { CircleAlert, Copy, Plus, Trash2 } from "./icons";
import { IconButton } from "./kit/IconButton";
import { lookOf } from "./look";

const STATES = {
  running: "Running",
  waiting: "Waiting for you",
  done: "Done",
  failed: "Failed",
  skipped: "Skipped",
  stopped: "Stopped",
} as const;

interface Props {
  /** The whole flow, Repeat steps and all. */
  graph: Graph;
  /** The step cards the flow carries. */
  styles?: Record<string, StepStyle>;
  selected: string | null;
  run: RunState | null;
  /** Steps to point out as needing a fix. */
  marked: ReadonlySet<string>;
  onSelect: (id: string) => void;
  /** Left out while the flow cannot change. */
  actions?: {
    add: (id: string) => void;
    duplicate: (id: string) => void;
    remove: (id: string) => void;
  };
}

/** Up and down move along the list, as in any list of things to choose. */
function move(event: KeyboardEvent<HTMLButtonElement>) {
  const step = { ArrowUp: -1, ArrowDown: 1 }[event.key];
  if (!step) return;
  event.preventDefault();
  const rows = [...event.currentTarget.closest("ol")!.querySelectorAll<HTMLElement>(".preset")];
  rows[rows.indexOf(event.currentTarget) + step]?.focus();
}

/** The same flow as the canvas, as a list that reads top to bottom. */
export function StepList(props: Props) {
  /** Removes a step and leaves the keys on the one that took its place. */
  const remove = (from: HTMLElement, id: string) => {
    const list = from.closest("ol")!;
    const at = [...list.children].indexOf(from.closest("li")!);
    props.actions?.remove(id);
    requestAnimationFrame(() => {
      const left = list.querySelectorAll<HTMLElement>(".preset");
      (left[at] ?? left[at - 1])?.focus();
    });
  };

  return (
    <ol className="step-list" aria-label="Steps in the order they run">
      {runOrder(props.graph).map(({ node, depth, after }) => {
        const look = lookOf(node, props.styles);
        const Icon = look.Icon;
        const waiting = props.run?.checkpoints.some((c) => c.node === node.id);
        const state = waiting ? "waiting" : props.run?.nodes[node.id]?.status;
        return (
          <li key={node.id} style={{ marginLeft: `${depth * 2}rem` }}>
            <button
              type="button"
              className="preset"
              aria-current={props.selected === node.id || undefined}
              onClick={() => props.onSelect(node.id)}
              onKeyDown={(event) => {
                if (event.key === "Delete" && props.actions) remove(event.currentTarget, node.id);
                else move(event);
              }}
            >
              <span className="badge" data-tone={look.tone} title={look.name}>
                <Icon size={18} aria-hidden="true" />
              </span>
              <span className="min-w-0 flex-1">
                <span className="preset-name">{node.id}</span>
                <span className="station-detail">{preview(node)}</span>
                {after.length > 0 && <span className="station-detail">After {after.join(", ")}</span>}
              </span>
              {state && <span className="tag">{STATES[state]}</span>}
              {!state && props.marked.has(node.id) && (
                <span className="station-state text-fail">
                  <CircleAlert size={13} aria-hidden="true" /> Needs fixing
                </span>
              )}
            </button>
            {props.actions && (
              <>
                <IconButton
                  label={`Add a step after ${node.id}`}
                  icon={<Plus size={15} aria-hidden="true" />}
                  onClick={() => props.actions!.add(node.id)}
                />
                <IconButton
                  label={`Duplicate ${node.id}`}
                  icon={<Copy size={15} aria-hidden="true" />}
                  onClick={() => props.actions!.duplicate(node.id)}
                />
                <IconButton
                  label={`Delete ${node.id}`}
                  icon={<Trash2 size={15} aria-hidden="true" />}
                  onClick={(event) => remove(event.currentTarget, node.id)}
                />
              </>
            )}
          </li>
        );
      })}
    </ol>
  );
}
