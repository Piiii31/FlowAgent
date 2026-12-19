import { askWords, flowTool, type ChatItem } from "../flow/chat";
import { Answer } from "./Answer";

type Ask = Extract<ChatItem, { type: "ask" }>;

const EDITS = ["Write", "Edit", "NotebookEdit"];
const COMMANDS = ["Bash", "PowerShell"];

const ANSWERS = {
  allowed: "Allowed",
  denied: "Denied",
  unanswered: "Not answered",
  elsewhere: "Answered on another device",
};

/** A mission as it is proposed: what will be made, and the pieces it is cut into. */
function Plan({ ask }: { ask: Ask }) {
  const words = (value: unknown) => (typeof value === "string" ? value : "");
  const pieces = Array.isArray(ask.input.pieces) ? (ask.input.pieces as Record<string, unknown>[]) : [];
  return (
    <div className="ask-mission">
      <p>
        <strong>{words(ask.input.name)}</strong>
      </p>
      {words(ask.input.goal) && <p className="selectable">{words(ask.input.goal)}</p>}
      {words(ask.input.reuse) && (
        <p>
          Takes over <strong>{words(ask.input.reuse)}</strong>, built before on this computer.
        </p>
      )}
      {pieces.length > 0 && (
        <ol className="ask-text" tabIndex={0} aria-label="Its pieces">
          {pieces.map((piece) => {
            const after = Array.isArray(piece.after) ? piece.after.join(", ") : "";
            return (
              <li key={words(piece.id)}>
                {words(piece.title) || words(piece.id)}
                {after && <span className="hint"> after {after}</span>}
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}

/** Everything the person is asked to allow, in full: nothing is cut off. */
function Detail({ ask }: { ask: Ask }) {
  const text = (key: string) => (typeof ask.input[key] === "string" ? (ask.input[key] as string) : "");
  const block = (content: string, label: string) => (
    <pre className="mono selectable ask-text" tabIndex={0} aria-label={label}>
      {content}
    </pre>
  );
  const path = text("file_path") || text("notebook_path");

  if (ask.tool === "ExitPlanMode") {
    return (
      <div className="ask-text" tabIndex={0} aria-label="The plan">
        <Answer text={text("plan")} />
      </div>
    );
  }
  if (COMMANDS.includes(ask.tool)) {
    return (
      <>
        {text("description") && <p className="hint">{text("description")}</p>}
        {block(text("command"), "The command")}
      </>
    );
  }
  if (EDITS.includes(ask.tool)) {
    return (
      <>
        <p className="mono selectable">{path}</p>
        {ask.tool === "Write" && block(text("content"), "What will be written")}
        {ask.tool === "Edit" && (
          <>
            <p className="label">Replace</p>
            {block(text("old_string"), "The text to replace")}
            <p className="label">With</p>
            {block(text("new_string"), "The new text")}
          </>
        )}
        {ask.tool === "NotebookEdit" && block(text("new_source"), "The new cell")}
      </>
    );
  }
  const flow = flowTool(ask.tool);
  if (flow === "propose_mission") return <Plan ask={ask} />;
  if (flow === "continue_mission") {
    return (
      <p>
        The mission <strong>{text("name")}</strong>, begun here before. Pieces already done are skipped.
      </p>
    );
  }
  if (flow === "run_flow" || flow === "start_flow") {
    const given = Object.entries((ask.input.inputs ?? {}) as Record<string, unknown>);
    return (
      <>
        <p>
          The flow <strong>{text("name")}</strong>
          {text("model") && (
            <>
              , every step on <span className="mono">{text("model")}</span>
            </>
          )}
        </p>
        {given.length > 0 &&
          block(given.map(([key, value]) => `${key}: ${typeof value === "string" ? value : JSON.stringify(value)}`).join("\n"), "What it is given")}
        <p className="hint">It runs in the background and spends what its steps cost.</p>
      </>
    );
  }
  if (flow === "write_flow") return block(text("markdown"), "The flow file that will be saved");
  if (ask.tool === "WebFetch") return block(text("url"), "The address");
  if (ask.tool === "WebSearch") return block(text("query"), "The search");
  return block(JSON.stringify(ask.input, null, 2), "What it will be given");
}

/** What a yes lets a flow do: it is read before the yes, and kept with the answer. */
function Wants({ wants }: { wants: string[] }) {
  if (wants.length === 0) return null;
  return (
    <div className="ask-wants">
      <p className="label">A yes lets it</p>
      <ul>
        {wants.map((want) => (
          <li key={want}>{want}</li>
        ))}
      </ul>
    </div>
  );
}

/** A question from whoever answers in the chat, and afterwards what was answered. */
export function PermissionCard(props: {
  ask: Ask;
  /** Who is asking: "Claude", "OpenRouter" and so on. */
  who?: string;
  /** What happens once a plan is approved, in a line. */
  goesOn?: string;
  onAnswer: (id: string, allowed: boolean, always?: boolean) => void;
}) {
  const { ask, who = "Claude", goesOn = "" } = props;
  const plan = ask.tool === "ExitPlanMode";
  const mission = ["propose_mission", "continue_mission"].includes(flowTool(ask.tool) ?? "");
  const wants = plan ? `${who} has a plan` : `${who} wants to ${askWords(ask.tool)}`;

  if (ask.answer) {
    return (
      <details className="ask-done">
        <summary>
          {ANSWERS[ask.answer]}: {plan ? "the plan" : askWords(ask.tool)}{" "}
          {!plan && <span className="mono">{ask.summary}</span>}
        </summary>
        <Detail ask={ask} />
        <Wants wants={ask.wants} />
      </details>
    );
  }

  return (
    <div className="ask-card" role="group" aria-label={wants}>
      <p>
        <strong>{wants}</strong>
      </p>
      <Detail ask={ask} />
      <Wants wants={ask.wants} />
      {mission ? (
        <p className="hint">
          Nothing else is asked while it keeps inside these. It shows on a board beside the chat.
        </p>
      ) : (
        ask.wants.length > 0 && <p className="hint">A yes holds for the rest of this chat.</p>
      )}
      {ask.risky && (
        <p className="warn">
          This file is outside the working folder, or decides what may run in it.
        </p>
      )}
      {COMMANDS.includes(ask.tool) && (
        <p className="hint">A command can do anything you can do on this computer. Read it first.</p>
      )}
      {plan && (
        <p className="hint">
          {goesOn ? `${goesOn} ` : ""}To change the plan, press Change the plan and write what to change in the box
          below.
        </p>
      )}
      <div className="mt-2 flex flex-wrap gap-2">
        <button
          type="button"
          className={`btn ${ask.risky ? "btn-danger" : "btn-primary"}`}
          onClick={() => props.onAnswer(ask.id, true)}
        >
          {plan ? "Approve and go ahead" : mission ? "Approve the mission" : "Allow"}
        </button>
        <button type="button" className="btn" onClick={() => props.onAnswer(ask.id, false)}>
          {plan ? "Change the plan" : mission ? "Not now" : "Deny"}
        </button>
        {EDITS.includes(ask.tool) && !ask.risky && (
          <button type="button" className="btn btn-quiet" onClick={() => props.onAnswer(ask.id, true, true)}>
            Always allow edits in this chat
          </button>
        )}
      </div>
    </div>
  );
}
