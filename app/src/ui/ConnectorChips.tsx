// The connectors picked for a flow Claude is about to plan, and a button that
// adds another.

import { useState } from "react";
import type { McpServer } from "../flow/types";
import { NameArt } from "./art";
import { ConnectorDialog } from "./ConnectorDialog";
import { Plus, X } from "./icons";

export function ConnectorChips(props: {
  folder: string;
  chosen: McpServer[];
  onChange: (chosen: McpServer[]) => void;
  disabled?: boolean;
}) {
  const [adding, setAdding] = useState(false);
  const { chosen } = props;

  return (
    <div className="chips">
      {chosen.map((server) => (
        <span key={server.name} className="chip">
          <NameArt name={server.name} plug config={server.config} />
          <span>{server.name}</span>
          <button
            type="button"
            className="chip-remove"
            aria-label={`Remove ${server.name}`}
            disabled={props.disabled}
            onClick={() => props.onChange(chosen.filter((other) => other !== server))}
          >
            <X size={13} aria-hidden="true" />
          </button>
        </span>
      ))}
      <button type="button" className="chip chip-add" disabled={props.disabled} onClick={() => setAdding(true)}>
        <Plus size={14} aria-hidden="true" /> Add a connector
      </button>
      {adding && (
        <ConnectorDialog
          folder={props.folder}
          servers={chosen}
          // The dialog gives a free name, or the name these settings already have.
          onAdd={(name, config) => {
            if (!chosen.some((server) => server.name === name)) props.onChange([...chosen, { name, config }]);
          }}
          onClose={() => setAdding(false)}
        />
      )}
    </div>
  );
}
