import { Handle, Position, type Node, type NodeProps } from "@xyflow/react";
import { BellDuo as Bell, BellOffDuo as BellOff, PlayDuo as Play } from "../ui/icons";

export type EndData =
  | {
      end: "start";
      /** How many things a run asks for before it starts. */
      asks: number;
      onPress: () => void;
    }
  | { end: "notify"; on: boolean; onPress: () => void };

export type EndNode = Node<EndData, "end">;

/** Where a run starts, and who hears that it ended. Neither is a step. */
export function End({ data }: NodeProps<EndNode>) {
  const start = data.end === "start";
  const Icon = start ? Play : data.on ? Bell : BellOff;
  const detail = start
    ? data.asks === 0
      ? "When you press Run"
      : `Asks you ${data.asks} ${data.asks === 1 ? "thing" : "things"} first`
    : data.on
      ? "On: tells you when done"
      : "Off";

  return (
    <button
      type="button"
      className="station nodrag nopan"
      data-end={data.end}
      aria-pressed={data.end === "notify" ? data.on : undefined}
      title={start ? "Show what a run asks for" : "Turn the notification on or off"}
      onClick={data.onPress}
    >
      {!start && <Handle type="target" position={Position.Left} isConnectable={false} />}
      <span className="badge" data-tone={start ? "lime" : "amber"}>
        <Icon size={18} aria-hidden="true" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="station-name">
          <span>{start ? "Start" : "Notify you"}</span>
        </span>
        <span className="station-detail station-said">{detail}</span>
      </span>
      {start && <Handle type="source" position={Position.Right} isConnectable={false} />}
    </button>
  );
}
