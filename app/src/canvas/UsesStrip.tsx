// "This flow uses: Gmail and Google Calendar", on the canvas: the outside things a
// flow reaches, each with whether it answers. One that cannot work shows red,
// with a button to put that right.

import { SAYS } from "../flow/connectorStatus";
import { usesWords, type Use } from "../flow/cards";
import { NameArt } from "../ui/art";
import { ProviderArt } from "../ui/brand";
import { CircleAlert } from "../ui/icons";

export function UsesStrip({ uses, onConnect }: { uses: Use[]; onConnect: (name: string) => void }) {
  if (uses.length === 0) return null;
  return (
    <section className="uses" aria-label={`This flow uses ${usesWords(uses)}`}>
      <span className="uses-lead">This flow uses</span>
      <ul>
        {uses.map((use) => {
          const word = use.word ?? SAYS[use.status].word;
          // A model's provider is put right in Settings; a connector is connected.
          const verb = use.provider ? "Set up" : "Connect";
          return (
            <li key={use.name} className="uses-item" data-tone={use.tone}>
              {use.provider ? <ProviderArt provider={use.provider} /> : <NameArt name={use.name} plug config={use.config} />}
              <span className="uses-name">{use.label}</span>
              {use.tone === "bad" ? (
                <>
                  <span className="uses-word">
                    <CircleAlert size={12} aria-hidden="true" /> {word}
                  </span>
                  <button
                    type="button"
                    className="btn btn-small"
                    aria-label={`${verb} ${use.label}`}
                    onClick={() => onConnect(use.name)}
                  >
                    {verb}
                  </button>
                </>
              ) : (
                <span className="sr-only">{word}</span>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
