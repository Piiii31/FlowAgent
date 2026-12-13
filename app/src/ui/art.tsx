import { appOf } from "../flow/appUse";
import { brandOf } from "../flow/connectors";
import { tileTone } from "../flow/labels";
import type { Family } from "../flow/models";
import { BrandArt, LOGOS } from "./brand";
import { AppsDuo, Plug } from "./icons";

/* What stands for a thing picked from a list. The name is always written
   beside it. */

/** Claude's mark, with an edge in its own colour for each family of model. */
export function ModelArt({ family }: { family: Family }) {
  return (
    <span className="art art-model" data-family={family} aria-hidden="true">
      <img src={LOGOS.claude} alt="" draggable={false} />
    </span>
  );
}

/** A skill is known by its first letter, each in its own colour. A connector
 *  shows its company's logo when its settings prove whose it is, else a plug. */
export function NameArt({ name, plug, config }: { name: string; plug?: boolean; config?: unknown }) {
  const brand = brandOf(config);
  if (brand) return <BrandArt brand={brand} />;
  // One of your own apps looks like the place it is in.
  if (appOf(config))
    return (
      <span className="art art-name" data-tone={tileTone(name)} aria-hidden="true">
        <AppsDuo size={15} />
      </span>
    );
  return (
    <span className="art art-name" data-tone={tileTone(name)} aria-hidden="true">
      {plug ? <Plug size={15} /> : name.slice(0, 1).toUpperCase()}
    </span>
  );
}
