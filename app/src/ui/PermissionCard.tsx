import { askWords, type ChatItem } from "../flow/chat";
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
  if (ask.tool === "WebFetch") return block(text("url"), "The address");
  if (ask.tool === "WebSearch") return block(text("query"), "The search");
  return block(JSON.stringify(ask.input, null, 2), "What it will be given");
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
  const wants = plan ? `${who} has a plan` : `${who} wants to ${askWords(ask.tool)}`;

  if (ask.answer) {
    return (
      <details className="ask-done">
        <summary>
          {ANSWERS[ask.answer]}: {plan ? "the plan" : askWords(ask.tool)}{" "}
          {!plan && <span className="mono">{ask.summary}</span>}
        </summary>
        <Detail ask={ask} />
      </details>
    );
  }

  return (
    <div className="ask-card" role="group" aria-label={wants}>
      <p>
        <strong>{wants}</strong>
      </p>
      <Detail ask={ask} />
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
          {plan ? "Approve and go ahead" : "Allow"}
        </button>
        <button type="button" className="btn" onClick={() => props.onAnswer(ask.id, false)}>
          {plan ? "Change the plan" : "Deny"}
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
