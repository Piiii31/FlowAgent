import { useCallback, useReducer, useRef } from "react";
import { api } from "./api";
import type { SkillNeed } from "./flow/agent";
import { finding, NOT_LOOKING } from "./flow/skills";
import type { Flow } from "./flow/types";

/** The search for skills for the steps of the open flow. Nothing it finds is
    installed until the person has read it and said yes. */
export function useSkillSearch() {
  const [search, dispatch] = useReducer(finding, NOT_LOOKING);
  /** Counts flows, so that an answer for one that has gone is let go. */
  const serial = useRef(0);

  const look = (flow: Flow, folder: string, needs: SkillNeed[], userSettings: boolean) => {
    const steps = needs.map((need) => need.step);
    const mine = serial.current;
    dispatch({ type: "looking", steps });
    api.findStepSkills(flow, folder, needs, userSettings).then(
      (result) => mine === serial.current && dispatch({ type: "found", steps, result }),
      (e) => mine === serial.current && dispatch({ type: "failed", steps, error: String(e) }),
    );
  };

  /** Another flow has taken its place. */
  const forget = useCallback(() => {
    serial.current++;
    dispatch({ type: "forget" });
  }, []);

  return { search, look, forget };
}
