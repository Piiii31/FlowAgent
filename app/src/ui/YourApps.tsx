import type { AppInfo, Description } from "../api";
import { stepUses } from "../flow/appUse";
import { NameArt } from "./art";

/**
 * The apps of yours that a flow from outside wants to use. The flow carries only
 * an app's id, so the name is the one you have it under.
 */
export function YourApps(props: {
  used: Description["apps"];
  /** Your apps, or null while they are being read. */
  mine: Pick<AppInfo, "id" | "name" | "hasData">[] | null;
}) {
  const known = props.mine !== null;
  const have = (id: string) => props.mine?.find((app) => app.id === id && app.hasData);
  const missing = known && props.used.some((use) => !have(use.app));
  return (
    <>
      <ul className="matches" aria-label="Apps this flow uses">
        {props.used.map((use) => {
          const app = have(use.app);
          return (
            <li key={use.connector} className="flex items-start gap-3">
              <NameArt name={use.app} plug config={{ app: use.app }} />
              <span className="min-w-0 flex-1">
                <strong>{app?.name ?? use.connector}</strong>
                {known && !app && (
                  <span className="bad block">{use.connector} is not on this computer.</span>
                )}
                {stepUses(use.steps, use.changing).map((line) => (
                  <span key={line} className="hint block">
                    {line}
                  </span>
                ))}
              </span>
            </li>
          );
        })}
      </ul>
      {known && props.used.some((use) => have(use.app)) && (
        <p className="warn mt-2">
          This flow asks before it touches your data, even if you have allowed another flow.
        </p>
      )}
      {missing && (
        <p className="hint mt-2">
          To run it, ask for the app file from whoever sent this, and add it under Apps.
        </p>
      )}
    </>
  );
}
