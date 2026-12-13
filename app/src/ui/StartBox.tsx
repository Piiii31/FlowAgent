// What an empty canvas asks: say what the flow should do, pick its connectors,
// and Claude builds it.

import { useState } from "react";
import type { McpServer } from "../flow/types";
import { ConnectorChips } from "./ConnectorChips";
import { Sparkles } from "./icons";

export function StartBox(props: {
  folder: string;
  /** The connectors an empty flow already has. */
  servers: McpServer[];
  onBuild: (description: string, connectors: McpServer[]) => void;
  onOpen: () => void;
}) {
  const [description, setDescription] = useState("");
  const [connectors, setConnectors] = useState(props.servers);
  const build = () => description.trim() && props.onBuild(description, connectors);

  return (
    <div className="empty">
      <div className="start-box">
        <h2>What should your flow do?</h2>
        <textarea
          className="field"
          aria-label="What should your flow do?"
          placeholder="Read this week's issues, research the two biggest from different sides, and write me a short report."
          rows={3}
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
              e.preventDefault();
              build();
            }
          }}
        />
        <ConnectorChips folder={props.folder} chosen={connectors} onChange={setConnectors} />
        <div className="empty-actions">
          <button type="button" className="btn btn-primary" disabled={!description.trim()} onClick={build}>
            <Sparkles size={16} aria-hidden="true" /> Build it with Claude
          </button>
          <button type="button" className="btn" onClick={props.onOpen}>
            Open a flow file
          </button>
        </div>
        <p>Or add a step from the list and press its + for the next one. A flow file can be dropped here.</p>
      </div>
    </div>
  );
}
