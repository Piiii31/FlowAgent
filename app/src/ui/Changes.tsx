import type { FlowDiff } from "../flow/diff";

/** What would be different, before it is applied. */
export function Changes({ changes }: { changes: FlowDiff }) {
  return (
    <ul className="changes">
      {changes.added.map((id) => (
        <li key={`add ${id}`} data-kind="added">
          <strong>{id}</strong> is added
        </li>
      ))}
      {changes.removed.map((id) => (
        <li key={`remove ${id}`} data-kind="removed">
          <strong>{id}</strong> is removed
        </li>
      ))}
      {changes.changed.map(({ id, what }) => (
        <li key={`change ${id}`} data-kind="changed">
          <strong>{id}</strong>: {what.join(", ")}
        </li>
      ))}
      {changes.rewired && <li data-kind="changed">The lines between steps change</li>}
      {changes.asks.map((label) => (
        <li key={`ask ${label}`} data-kind="added">
          It asks you a new question: <strong>{label}</strong>
        </li>
      ))}
      {changes.allows.map((tool) => (
        <li key={`allow ${tool}`} data-kind="allows">
          Steps may now use <code className="mono">{tool}</code>
        </li>
      ))}
    </ul>
  );
}
