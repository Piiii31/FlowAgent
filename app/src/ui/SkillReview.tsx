import { useEffect, useState } from "react";
import { api, type Review } from "../api";
import { Dialog } from "./Dialog";
import { Check } from "./fields";

/** What a skill holds, read before anything is installed. */
export function SkillReview(props: {
  repo: string;
  /** The commit or tag to read; the newest when `null`. */
  gitRef: string | null;
  paths: string[];
  folder: string;
  /** For a skill that was found for a step: why it was picked, and what the
      reader of it says to know first. */
  why?: string;
  warnings?: string[];
  onClose: () => void;
  onInstalled: (names: string[]) => void;
}) {
  const [review, setReview] = useState<Review | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [everywhere, setEverywhere] = useState(false);
  const [agreed, setAgreed] = useState(false);
  const [busy, setBusy] = useState(false);
  const wanted = props.paths.join("\n");

  useEffect(() => {
    let live = true;
    setReview(null);
    setError(null);
    api.reviewSkills(props.repo, props.gitRef, wanted.split("\n")).then(
      (found) => live && setReview(found),
      (e) => live && setError(String(e)),
    );
    return () => {
      live = false;
    };
  }, [props.repo, props.gitRef, wanted]);

  const risky = review?.skills.some((s) => s.risky.length > 0) ?? false;

  const install = async () => {
    if (!review) return;
    setBusy(true);
    setError(null);
    try {
      const names = await api.installSkills(
        review.repo,
        review.sha,
        props.paths,
        everywhere ? null : props.folder,
        risky && agreed,
      );
      props.onInstalled(names);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Dialog
      title="Install skills"
      onClose={props.onClose}
      actions={
        <>
          <button type="button" className="btn" onClick={props.onClose}>
            Cancel
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!review || busy || (risky && !agreed)}
            onClick={install}
          >
            {busy ? "Installing" : "Install"}
          </button>
        </>
      }
    >
      {props.why && <p>{props.why}</p>}
      {props.warnings && props.warnings.length > 0 && (
        <div className="warn mt-2">
          <strong>Worth knowing before you add it:</strong>
          <ul>
            {props.warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
      )}
      {!review && !error && <p className="hint">Reading {props.repo}</p>}
      {error && <p className="bad selectable">{error}</p>}
      {review && (
        <>
          <p className="hint mono">
            {review.repo} {review.sha.slice(0, 12)}
          </p>
          {review.skills.map((skill) => (
            <article key={skill.path} className="card mt-3">
              <h3 className="font-extrabold">{skill.name}</h3>
              {skill.risky.length > 0 && (
                <div className="warn mt-2">
                  <strong>This skill can run code on your computer.</strong>
                  <ul>
                    {skill.risky.map((why) => (
                      <li key={why}>{why}</li>
                    ))}
                  </ul>
                </div>
              )}
              {skill.notes.map((note) => (
                <p key={note} className="hint">
                  {note}
                </p>
              ))}
              <details className="mt-2">
                <summary>Instructions the model will follow</summary>
                <pre className="mono selectable scroll-box">{skill.instructions}</pre>
              </details>
              <details>
                <summary>
                  {skill.files.length} {skill.files.length === 1 ? "file" : "files"}
                </summary>
                <pre className="mono selectable scroll-box">{skill.files.join("\n")}</pre>
              </details>
            </article>
          ))}
          <fieldset className="mt-3">
            <legend className="label">Install for</legend>
            <label className="check">
              <input type="radio" checked={!everywhere} onChange={() => setEverywhere(false)} />
              <span>
                This folder only <span className="hint mono block">{props.folder}</span>
              </span>
            </label>
            <label className="check">
              <input type="radio" checked={everywhere} onChange={() => setEverywhere(true)} />
              <span>All your projects</span>
            </label>
          </fieldset>
          {risky && (
            <Check
              checked={agreed}
              onChange={setAgreed}
              label="I have read what it does and I want it installed"
            />
          )}
        </>
      )}
    </Dialog>
  );
}
