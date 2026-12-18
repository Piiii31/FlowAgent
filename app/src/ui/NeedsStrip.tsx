import type { N8nNeed } from "../flow/n8n";
import { Plug, X } from "./icons";

const steps = (n: number) => `${n} ${n === 1 ? "step" : "steps"}`;

/**
 * Under the canvas of a flow that came from n8n: the services its steps used there, a button
 * for each to look for a connector (a way for a step to reach the service). A connector found
 * here is given to the steps that need it, and shows on them as a card, like any other.
 * Nothing is added before the person has seen it. It stays one slim bar so the canvas keeps
 * its room.
 */
export function NeedsStrip(props: { needs: N8nNeed[]; onFind: (need: N8nNeed) => void; onDismiss: () => void }) {
  const { needs } = props;
  if (needs.length === 0) return null;
  return (
    <section className="needs-strip" aria-label="What this flow needs">
      <strong>Used in n8n, needs a connector:</strong>
      {needs.map((need) => (
        <button
          key={need.service}
          type="button"
          className="btn btn-small"
          aria-label={`Find a connector for ${need.service} (${steps(need.steps.length)})`}
          title={`Find a connector for ${need.service}. It is for ${steps(need.steps.length)}.`}
          onClick={() => props.onFind(need)}
        >
          <Plug size={14} aria-hidden="true" /> {need.service}
        </button>
      ))}
      <button
        type="button"
        className="btn btn-small btn-quiet needs-away"
        aria-label="Not now"
        title="Not now"
        onClick={props.onDismiss}
      >
        <X size={14} aria-hidden="true" />
      </button>
    </section>
  );
}
