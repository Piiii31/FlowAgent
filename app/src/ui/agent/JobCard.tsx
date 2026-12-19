import { money } from "../../flow/form";
import { doingNow, isLive, JOB_STATE, type FlowJob } from "../../flow/jobs";
import { Check, CircleAlert, ExternalLink, LoaderCircle, Square, Workflow } from "../icons";

/** One flow a model started: what it is doing, what it has cost, and how to stop or open it. */
export function JobCard({
  job,
  onOpen,
  onStop,
}: {
  job: FlowJob;
  onOpen?: (path: string) => void;
  onStop?: (job: FlowJob) => void;
}) {
  const live = isLive(job);
  const doing = doingNow(job);
  const inputs = Object.entries(job.inputs);
  return (
    <div className="job-card" data-state={job.state} role="group" aria-label={`Flow ${job.flow}`}>
      <p className="job-head">
        <Workflow size={16} aria-hidden="true" />
        <strong>{job.flow}</strong>
        <span className="job-state">
          {live ? (
            <LoaderCircle size={14} aria-hidden="true" />
          ) : job.state === "succeeded" ? (
            <Check size={14} aria-hidden="true" />
          ) : (
            <CircleAlert size={14} aria-hidden="true" />
          )}
          {JOB_STATE[job.state]}
        </span>
      </p>
      {inputs.length > 0 && (
        <p className="job-given hint">
          {inputs.map(([key, value]) => `${key}: ${value.split("\n")[0].slice(0, 60)}`).join(" · ")}
        </p>
      )}
      {live && doing && (
        <p className="hint" role="status">
          {doing}
        </p>
      )}
      {job.error && !live && <p className="bad selectable">{job.error}</p>}
      <p className="hint">
        {money(job.costUsd)}
        {job.model ? ` · every step on ${job.model}` : ""}
      </p>
      <div className="job-actions">
        {live && onStop && (
          <button type="button" className="btn btn-quiet" onClick={() => onStop(job)}>
            <Square size={14} aria-hidden="true" /> Stop
          </button>
        )}
        {job.source && onOpen && (
          <button type="button" className="btn btn-quiet" onClick={() => onOpen(job.source as string)}>
            <ExternalLink size={14} aria-hidden="true" /> Open the flow
          </button>
        )}
      </div>
    </div>
  );
}
