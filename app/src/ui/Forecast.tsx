import { useEffect, useState } from "react";
import { api, type RunRecord } from "../api";
import {
  estimateFor,
  estimateWords,
  overCap,
  pressureWords,
  type Allowances,
  type Estimate,
  type Pressure,
} from "../flow/spending";
import { Check } from "./fields";

/** What the run about to start is expected to cost, and a stop if a limit was reached. */
export function Forecast(props: {
  estimate: Estimate | null;
  pressure: Pressure | null;
  /** Whether the person said to run it although the day's or month's limit is reached. */
  agreed: boolean;
  onAgree: (agreed: boolean) => void;
}) {
  const { estimate, pressure } = props;
  if (!estimate && !pressure) return null;
  return (
    <>
      {estimate && <p className="hint selectable mt-2">{estimateWords(estimate)}</p>}
      {pressure && (
        <div className="bad mt-2">
          <p>{pressureWords(pressure)}</p>
          <Check checked={props.agreed} onChange={props.onAgree} label="Run it anyway" />
        </div>
      )}
    </>
  );
}

/** Reads what past runs cost. `blocked` is true until a limit that was reached is allowed. */
export function useForecast(name: string, limits: Allowances) {
  const [runs, setRuns] = useState<RunRecord[] | null>(null);
  const [agreed, setAgreed] = useState(false);
  useEffect(() => {
    let live = true;
    api.historyList().then(
      (found) => live && setRuns(found),
      () => live && setRuns([]),
    );
    return () => {
      live = false;
    };
  }, []);
  const estimate = runs ? estimateFor(runs, name) : null;
  const pressure = runs ? overCap(runs, new Date(), limits) : null;
  return {
    blocked: pressure !== null && !agreed,
    node: <Forecast estimate={estimate} pressure={pressure} agreed={agreed} onAgree={setAgreed} />,
  };
}
