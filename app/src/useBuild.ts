import { useEffect, useRef, useState } from "react";
import { api, type BuildRequest, type Built } from "./api";
import { addLine } from "./flow/apps";

export interface BuildJob {
  /** The app being changed, or `null` for a new one. */
  id: string | null;
  /** The app's name, when one is being changed. */
  name: string;
  change: boolean;
  /** What Claude is doing, newest last. */
  lines: string[];
  /** Why it ended without an app. */
  failed?: string;
}

/**
 * The app being built. It lives with the whole window, not with the Apps screen,
 * so that it goes on while the person does other things.
 */
export function useBuild(ready: (built: Built, change: boolean) => void, failed: (job: BuildJob) => void) {
  const [job, setJob] = useState<BuildJob | null>(null);
  // The answer arrives minutes later, and goes to whatever listens then.
  const tell = useRef({ ready, failed });
  tell.current = { ready, failed };

  useEffect(() => {
    const listening = api.onBuildProgress((line) =>
      setJob((job) => (job && !job.failed ? { ...job, lines: addLine(job.lines, line) } : job)),
    );
    return () => void listening.then((stop) => stop());
  }, []);

  const start = async (request: BuildRequest, name: string) => {
    const change = request.id !== null;
    setJob({ id: request.id, name, change, lines: [] });
    try {
      const built = await api.appBuild(request);
      setJob(null);
      tell.current.ready(built, change);
    } catch (error) {
      if (String(error) === "stopped") return setJob(null);
      const ended = { id: request.id, name, change, lines: [], failed: String(error) };
      setJob(ended);
      tell.current.failed(ended);
    }
  };

  return { job, start, stop: () => void api.appBuildStop(), dismiss: () => setJob(null) };
}
