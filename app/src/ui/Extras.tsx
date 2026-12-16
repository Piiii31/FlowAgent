import { useState } from "react";
import { isRemovedApp } from "../flow/removedApp";
import type { McpServer } from "../flow/types";
import { NameArt } from "./art";
import { Box, Plug, Plus, Search, X } from "./icons";
import { IconButton } from "./kit/IconButton";

export interface SkillChoice {
  name: string;
  about: string;
}

const SHOWN = 8;

/**
 * The skills and connectors of a step or a speaker: two buttons that add, and a
 * row for each one chosen, which can take it away.
 */
export function Extras(props: {
  /** Whose they are, when a panel has more than one set. */
  of?: string;
  choices: SkillChoice[];
  skills: string[];
  onSkills: (skills: string[]) => void;
  /** The connectors the flow has. A step uses those it names. */
  servers: McpServer[];
  connectors: string[];
  onConnectors: (connectors: string[]) => void;
  /** Opens the dialog that adds one to the flow. */
  onNewConnector: () => void;
  /** Asks Claude to look on GitHub for one. */
  onFindSkill?: () => void;
}) {
  const [adding, setAdding] = useState<"skill" | "connector" | null>(null);
  const [query, setQuery] = useState("");
  const installed = new Set(props.choices.map((c) => c.name));
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = props.choices.filter(
    (c) =>
      !props.skills.includes(c.name) &&
      words.every((w) => `${c.name} ${c.about}`.toLowerCase().includes(w)),
  );
  const whose = props.of ? ` for ${props.of}` : "";

  const open = (what: "skill" | "connector") => {
    setQuery("");
    setAdding(adding === what ? null : what);
  };

  const add = (name: string) => {
    props.onSkills([...props.skills, name]);
    setQuery("");
    setAdding(null);
  };

  return (
    <div
      className="extras"
      onKeyDown={(e) => {
        if (e.key === "Escape" && adding) {
          e.stopPropagation();
          setAdding(null);
        }
      }}
    >
      <button
        type="button"
        className="wide"
        aria-label={props.of ? `Browse skills${whose}` : undefined}
        aria-expanded={adding === "skill"}
        onClick={() => open("skill")}
      >
        <Box size={18} aria-hidden="true" /> Browse skills…
      </button>
      {props.onFindSkill && (
        <button type="button" className="wide" onClick={props.onFindSkill}>
          <Search size={18} aria-hidden="true" /> Find a skill on GitHub
        </button>
      )}
      <button
        type="button"
        className="wide"
        aria-label={`Add a connector${whose}`}
        aria-expanded={adding === "connector"}
        onClick={() => open("connector")}
      >
        <Plug size={18} aria-hidden="true" /> Add a connector…
      </button>

      {adding === "skill" && (
        <>
          <input
            className="field mt-1"
            aria-label={`Search installed skills${whose}`}
            placeholder="Search installed skills"
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && matches[0] && add(matches[0].name)}
          />
          <ul className="matches">
            {matches.slice(0, SHOWN).map((choice) => (
              <li key={choice.name}>
                <button type="button" className="match" onClick={() => add(choice.name)}>
                  <NameArt name={choice.name} />
                  <span className="min-w-0 flex-1">
                    <strong>{choice.name}</strong>
                    <span className="hint line-clamp-2">{choice.about}</span>
                  </span>
                  <Plus size={16} aria-hidden="true" className="shrink-0" />
                </button>
              </li>
            ))}
            {matches.length > SHOWN && (
              <li className="hint px-2 py-1">{matches.length - SHOWN} more. Type to narrow.</li>
            )}
            {matches.length === 0 && (
              <li className="hint px-2 py-1">
                Nothing installed matches. Find new skills under Skills.
              </li>
            )}
          </ul>
        </>
      )}

      {adding === "connector" && (
        <>
          {props.servers.length > 0 && (
            <ul className="matches">
              {props.servers.map(({ name: server, config }) => (
                <li key={server}>
                  <label className="check match">
                    <input
                      type="checkbox"
                      checked={props.connectors.includes(server)}
                      onChange={(e) =>
                        props.onConnectors(
                          e.target.checked
                            ? [...props.connectors, server]
                            : props.connectors.filter((c) => c !== server),
                        )
                      }
                    />
                    <NameArt name={server} plug config={config} />
                    <span>{server}</span>
                  </label>
                </li>
              ))}
            </ul>
          )}
          <button
            type="button"
            className="btn btn-small mt-1"
            onClick={() => {
              setAdding(null);
              props.onNewConnector();
            }}
          >
            <Plug size={14} aria-hidden="true" /> Add a new connector
          </button>
        </>
      )}

      {(props.skills.length > 0 || props.connectors.length > 0) && (
        <ul className="chosen">
          {props.skills.map((name) => (
            <li key={`skill ${name}`}>
              <NameArt name={name} />
              <span className="min-w-0 flex-1">
                <strong>{name}</strong>
                {installed.has(name) ? (
                  <span className="hint block">Skill</span>
                ) : (
                  <span className="hint block text-fail">Skill, not installed</span>
                )}
              </span>
              <IconButton
                label={`Remove skill ${name}${whose}`}
                icon={<X size={15} aria-hidden="true" />}
                onClick={() => props.onSkills(props.skills.filter((s) => s !== name))}
              />
            </li>
          ))}
          {props.connectors.map((name) => (
            <li key={`connector ${name}`}>
              <NameArt name={name} plug config={props.servers.find((s) => s.name === name)?.config} />
              <span className="min-w-0 flex-1">
                <strong>{name}</strong>
                <span className="hint block">
                  {isRemovedApp(props.servers.find((s) => s.name === name)?.config) ? "App removed" : "Connector"}
                </span>
              </span>
              <IconButton
                label={`Remove connector ${name}${whose}`}
                icon={<X size={15} aria-hidden="true" />}
                onClick={() => props.onConnectors(props.connectors.filter((c) => c !== name))}
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
