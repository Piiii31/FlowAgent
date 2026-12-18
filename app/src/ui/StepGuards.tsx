import type { AgentNode } from "../flow/types";
import { Field, NumberField } from "./fields";

/**
 * What a step may not go past, so that one that goes wrong stops by itself.
 * Left empty, a step takes as many turns, as long and as many tool calls as it needs.
 */
export function StepGuards(props: { node: AgentNode; onPatch: (patch: Partial<AgentNode>) => void }) {
  const { node, onPatch } = props;
  return (
    <>
      <Field
        label="Most turns this step may take"
        hint="A turn is one answer from the model, with or without tools. Empty means as many as it needs."
      >
        <NumberField
          label="Most turns this step may take"
          value={node.max_turns}
          min={1}
          step={1}
          optional
          onChange={(max_turns) => onPatch({ max_turns })}
        />
      </Field>
      <Field label="Time limit for this step, in minutes" hint="The step is stopped when it runs longer.">
        <NumberField
          label="Time limit for this step, in minutes"
          value={node.timeout_minutes}
          min={1}
          step={1}
          optional
          onChange={(timeout_minutes) => onPatch({ timeout_minutes })}
        />
      </Field>
      <Field
        label="Most tool calls this step may make"
        hint="Whatever you set, a step that makes the same tool call 8 times in a row is stopped."
      >
        <NumberField
          label="Most tool calls this step may make"
          value={node.max_tool_calls}
          min={1}
          step={1}
          optional
          onChange={(max_tool_calls) => onPatch({ max_tool_calls })}
        />
      </Field>
    </>
  );
}
