import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./api";
import { resolveTheme, type Settings } from "./flow/settings";
import { onSystemTheme, paint, remembered, systemIsDark } from "./theme";

/** The settings, applied to the page as they change and saved as they are made. */
export function useSettings(onError: (error: unknown) => void) {
  const [settings, setSettings] = useState<Settings>(remembered);
  const [loaded, setLoaded] = useState(false);
  const latest = useRef(settings);
  latest.current = settings;

  useEffect(() => {
    api.settingsGet().then((found) => {
      latest.current = found;
      setSettings(found);
      setLoaded(true);
    }, onError);
  }, [onError]);

  const [systemDark, setSystemDark] = useState(systemIsDark);
  useEffect(() => {
    paint(settings);
    return onSystemTheme(() => {
      paint(settings);
      setSystemDark(systemIsDark());
    });
  }, [settings]);

  /** Only once the file has been read, so that defaults never overwrite it. */
  const update = useCallback(
    (patch: Partial<Settings>) => {
      const next = { ...latest.current, ...patch };
      latest.current = next;
      setSettings(next);
      api.settingsSave(next).catch(onError);
    },
    [onError],
  );

  /** What is on screen now, whether chosen here or taken from the system. */
  const dark = resolveTheme(settings.theme, systemDark) === "dark";

  return { settings, loaded, update, dark };
}
