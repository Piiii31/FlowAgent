import { useCallback, useEffect, useRef, useState } from "react";
import { api, type AppInfo } from "./api";
import { siteQuestion, waitingSites } from "./flow/apps";

/** The person's apps. Read again whenever the window is come back to. */
export function useApps(onError: (error: unknown) => void) {
  const [list, setList] = useState<AppInfo[] | null>(null);
  const refresh = useCallback(() => api.appsList().then(setList, onError), [onError]);
  useEffect(() => {
    void refresh();
    const again = () => void refresh();
    window.addEventListener("focus", again);
    return () => window.removeEventListener("focus", again);
  }, [refresh]);

  /** The app whose sites are being asked about, and whether it is then opened. */
  const [asking, setAsking] = useState<{ app: AppInfo; opening: boolean } | null>(null);
  // Opened without its internet: not asked again until FlowAgent starts again.
  const offline = useRef(new Set<string>());

  /** Shows the app. Asks first when it wants a site it has not been allowed. */
  const open = useCallback(
    async (id: string) => {
      try {
        // Read afresh: a build may just have changed what it reaches.
        const app = (await api.appsList()).find((one) => one.id === id);
        if (app && waitingSites(app).length > 0 && !offline.current.has(siteQuestion(app)))
          setAsking({ app, opening: true });
        else await api.appOpen(id);
      } catch (e) {
        onError(e);
      }
    },
    [onError],
  );

  /** What the person said to the question. */
  const answer = async (allow: boolean) => {
    if (!asking) return;
    const { app, opening } = asking;
    setAsking(null);
    try {
      if (allow) await api.appSites(app.id, true);
      else offline.current.add(siteQuestion(app));
      if (opening) await api.appOpen(app.id);
      await refresh();
    } catch (e) {
      onError(e);
    }
  };

  return {
    list,
    refresh,
    open,
    asking,
    answer,
    ask: (app: AppInfo) => setAsking({ app, opening: false }),
    cancel: () => setAsking(null),
    block: (app: AppInfo) => void api.appSites(app.id, false).then(refresh, onError),
  };
}
