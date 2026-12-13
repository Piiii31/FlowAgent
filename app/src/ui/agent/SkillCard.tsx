import type { SkillNeed } from "../../flow/agent";
import { money } from "../../flow/form";
import type { Finding, Suggestion } from "../../flow/skills";
import { Check, LoaderCircle, Plus } from "../icons";

/** The search for skills, as the panel shows it beside the flow. */
export interface SkillHand {
  search: Finding;
  /** The skills a step of the open flow has. */
  has: (step: string) => string[];
  onLook: (needs: SkillNeed[]) => void;
  onChoose: (suggestion: Suggestion) => void;
}

/** What Claude asked skills for, and what reading them found. */
export function SkillCard({ needs, hand }: { needs: SkillNeed[]; hand: SkillHand | null }) {
  if (!hand) {
    return <p className="hint">Claude asked for skills for another flow. Open that flow to look for them.</p>;
  }
  const { search } = hand;
  return (
    <section className="card skill-card" aria-label="Skills for this flow">
      {needs.map((need) => {
        const found = search.found.filter((one) => one.step === need.step);
        const has = hand.has(need.step);
        return (
          <div key={`${need.step} ${need.search}`} className="skill-need">
            <p>
              <strong>{need.step}</strong> <span className="hint">{need.search}</span>
            </p>
            {search.looking.includes(need.step) ? (
              <p className="hint skill-wait" role="status">
                <LoaderCircle size={14} aria-hidden="true" /> Looking for skills…
              </p>
            ) : found.length > 0 ? (
              <ul>
                {found.map((one) => {
                  const added = has.includes(one.skill.name);
                  return (
                    <li key={one.skill.id}>
                      <button
                        type="button"
                        className={added ? "tag tag-skill" : "tag tag-found"}
                        disabled={added}
                        aria-label={
                          added
                            ? `${one.skill.name} is on ${need.step}`
                            : `Read ${one.skill.name} before adding it to ${need.step}`
                        }
                        onClick={() => hand.onChoose(one)}
                      >
                        {added ? <Check size={12} aria-hidden="true" /> : <Plus size={12} aria-hidden="true" />}
                        <span>{one.skill.name}</span>
                      </button>
                      <span className="hint">{one.why}</span>
                    </li>
                  );
                })}
              </ul>
            ) : search.looked.includes(need.step) ? (
              <p className="hint">Nothing new to add to this step.</p>
            ) : (
              <button type="button" className="link" onClick={() => hand.onLook([need])}>
                Look on GitHub
              </button>
            )}
          </div>
        );
      })}
      {search.problems.map((problem) => (
        <p key={problem} className="hint selectable">
          {problem}
        </p>
      ))}
      {search.cost > 0 && <p className="hint">Reading these cost {money(search.cost)}.</p>}
    </section>
  );
}
