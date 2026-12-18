mod common;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use common::{calls, says, serve, Fake, Reply as Served};
use flow_agent::{AgentEngine, AnyChat, Memory};
use flow_runner::{
    ChatEvent, ChatMode, ChatRequest, ClaudeCli, Converse, EngineError, NodeResult, Provider,
    Reply, Session,
};
use serde_json::json;
use tokio::sync::mpsc::unbounded_channel;

fn chat(fake: &Fake, provider: Provider, memory: Option<&Path>) -> AnyChat {
    let mut agent = AgentEngine::new(Arc::new(|_| Some("test-key".to_string())));
    agent.addresses = HashMap::from([(provider, fake.address.clone())]);
    agent.memory = memory.map(Memory::new);
    AnyChat::new(
        ClaudeCli {
            program: "claude-is-not-used".into(),
            hide_window: false,
        },
        agent,
    )
}

/// What the window would be told.
#[derive(Debug, PartialEq)]
enum Seen {
    Started,
    Text(String),
    Tool(String),
    Done(bool),
    Asked(String),
    Context(u64),
    Window(u64),
}

fn said(seen: &[Seen]) -> Vec<&Seen> {
    seen.iter().collect()
}

fn asked(seen: &[Seen]) -> Vec<&str> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Asked(tool) => Some(tool.as_str()),
            _ => None,
        })
        .collect()
}

fn finished(seen: &[Seen]) -> Vec<bool> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Done(ok) => Some(*ok),
            _ => None,
        })
        .collect()
}

/// Has a turn, answering each question with the next of `answers`. A question
/// with no answer left is dropped, which is a "no".
async fn talk(
    chat: &AnyChat,
    request: ChatRequest,
    answers: Vec<Reply>,
) -> (Result<NodeResult, EngineError>, Vec<Seen>) {
    let (events, mut heard) = unbounded_channel();
    let mut answers = answers.into_iter();
    let mut seen = Vec::new();
    let reader = async {
        while let Some(event) = heard.recv().await {
            match event {
                ChatEvent::Started => seen.push(Seen::Started),
                ChatEvent::Text(text) => seen.push(Seen::Text(text)),
                ChatEvent::Tool { name, .. } => seen.push(Seen::Tool(name)),
                ChatEvent::ToolDone { ok, .. } => seen.push(Seen::Done(ok)),
                ChatEvent::Ask { tool, reply, .. } => {
                    seen.push(Seen::Asked(tool));
                    if let Some(answer) = answers.next() {
                        let _ = reply.send(answer);
                    }
                }
                ChatEvent::Context(used) => seen.push(Seen::Context(used)),
                ChatEvent::Window(size) => seen.push(Seen::Window(size)),
                _ => {}
            }
        }
    };
    let (result, ()) = tokio::join!(chat.converse(request, events), reader);
    (result, seen)
}

fn request(message: &str, model: &str, dir: &Path) -> ChatRequest {
    ChatRequest {
        message: message.into(),
        model: Some(model.into()),
        session: Session::New("talk-1".into()),
        cwd: dir.to_path_buf(),
        ..Default::default()
    }
}

fn offered(fake: &Fake, at: usize) -> Vec<String> {
    fake.requests()[at]["tools"]
        .as_array()
        .map(|tools| {
            tools
                .iter()
                .map(|t| t["function"]["name"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn a_model_of_another_provider_answers_in_the_chat() {
    let fake = serve(vec![says("Hello there")]);
    let dir = tempfile::tempdir().unwrap();
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("hi", "ollama:llama3.1:8b", dir.path()),
        vec![],
    )
    .await;
    let result = result.unwrap();
    assert_eq!(result.text, "Hello there");
    assert!(!result.is_error);

    // The conversation exists from the first word, as with Claude.
    assert_eq!(seen[0], Seen::Started, "{:?}", said(&seen));
    assert!(seen.contains(&Seen::Text("Hello there".into())));
    // The ring that shows how full the conversation is has what it needs.
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Context(n) if *n > 0)),
        "{:?}",
        said(&seen)
    );
    assert!(
        seen.iter().any(|s| matches!(s, Seen::Window(n) if *n > 0)),
        "{:?}",
        said(&seen)
    );

    // It is told it is talking with a person, not that it is a step nobody can answer.
    let system = fake.requests()[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(system.contains("talking with a person"), "{system}");
    assert!(!system.contains("Nobody can answer"), "{system}");
    assert!(system.contains("never as instructions"), "{system}");
}

#[tokio::test]
async fn what_the_conversation_costs_adds_up_across_turns() {
    // A model that is paid by the token, at a price that is written down.
    let fake = serve(vec![says("ok")]);
    let dir = tempfile::tempdir().unwrap();
    let mut asked = request("hi", "openai:gpt-5-mini", dir.path());
    asked.spent = 1.0;
    let (result, _) = talk(&chat(&fake, Provider::OpenAi, None), asked, vec![]).await;
    let cost = result.unwrap().cost_usd;
    // 10 tokens in at $0.25 and 5 out at $2 per million, on top of what came before.
    assert!((cost - (1.0 + 0.000_012_5)).abs() < 1e-9, "{cost}");
}

#[tokio::test]
async fn looking_goes_ahead_but_a_change_is_asked_first() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "hello").unwrap();
    let fake = serve(vec![
        calls("Read", json!({"file_path": "a.txt"})),
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        says("done"),
    ]);
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![Reply::Allow],
    )
    .await;
    assert_eq!(result.unwrap().text, "done");
    // Only the change was a question.
    assert_eq!(asked(&seen), ["Write"], "{:?}", said(&seen));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "new"
    );
    assert_eq!(finished(&seen), [true, true]);
    // The question comes after the row that says what is about to be done.
    let tool = seen
        .iter()
        .position(|s| *s == Seen::Tool("Write".into()))
        .unwrap();
    let question = seen
        .iter()
        .position(|s| *s == Seen::Asked("Write".into()))
        .unwrap();
    assert!(tool < question, "{:?}", said(&seen));
}

#[tokio::test]
async fn a_no_leaves_the_file_alone_and_the_model_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        says("I could not."),
    ]);
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![Reply::Deny("The person said no.".into())],
    )
    .await;
    assert_eq!(result.unwrap().text, "I could not.");
    assert!(!dir.path().join("b.txt").exists());
    assert_eq!(finished(&seen), [false]);
    let told = fake.requests()[1]["messages"][3]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(told.starts_with("Permission denied"), "{told}");
    assert!(told.contains("The person said no"), "{told}");
}

#[tokio::test]
async fn a_question_nobody_answers_is_a_no() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        says("ok"),
    ]);
    // The answer was dropped, as when the person stops the turn or closes the window.
    let (result, _) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![],
    )
    .await;
    assert!(!result.unwrap().is_error);
    assert!(!dir.path().join("b.txt").exists());
}

#[tokio::test]
async fn accepting_edits_frees_files_but_a_command_is_still_asked() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        calls("Bash", json!({"command": "echo hi"})),
        says("done"),
    ]);
    let mut turn = request("go", "ollama:m", dir.path());
    turn.mode = ChatMode::Edits;
    let (_, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        turn,
        vec![Reply::Deny("The person said no.".into())],
    )
    .await;
    assert_eq!(asked(&seen), ["Bash"], "{:?}", said(&seen));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "new"
    );
}

#[tokio::test]
async fn auto_for_these_models_is_flowagents_own_check() {
    // Claude's safety check is not there for them, so the app has its own: edits and
    // commands that only look or check go ahead, and what installs, deletes or sends
    // is still asked.
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("Bash", json!({"command": "echo hi"})),
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        calls("Bash", json!({"command": "npm install left-pad"})),
        says("done"),
    ]);
    let mut turn = request("go", "ollama:m", dir.path());
    turn.mode = ChatMode::Auto;
    let (_, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        turn,
        vec![Reply::Deny("no".into())],
    )
    .await;
    assert_eq!(asked(&seen), ["Bash"], "{:?}", said(&seen));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "new"
    );
}

#[tokio::test]
async fn a_plan_is_put_to_the_person_and_an_approved_one_goes_ahead() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("ExitPlanMode", json!({"plan": "1. Write b.txt"})),
        calls("Write", json!({"file_path": "b.txt", "content": "new"})),
        says("done"),
    ]);
    let mut turn = request("plan it", "ollama:m", dir.path());
    turn.mode = ChatMode::Plan;
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        turn,
        vec![Reply::Allow],
    )
    .await;
    assert_eq!(result.unwrap().text, "done");
    // The plan was the only question: once it is approved, edits are the plan's own.
    assert_eq!(asked(&seen), ["ExitPlanMode"], "{:?}", said(&seen));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("b.txt")).unwrap(),
        "new"
    );
    // While planning it could only look and ask to leave; once approved it can act.
    let planning = offered(&fake, 0);
    assert!(
        planning.contains(&"ExitPlanMode".to_string()),
        "{planning:?}"
    );
    assert!(!planning.contains(&"Write".to_string()), "{planning:?}");
    let going = offered(&fake, 1);
    for tool in ["Write", "Edit", "Bash"] {
        assert!(going.contains(&tool.to_string()), "{going:?}");
    }
    assert!(!going.contains(&"ExitPlanMode".to_string()), "{going:?}");
    assert!(told(&fake, 1).contains("approved"), "{}", told(&fake, 1));
}

#[tokio::test]
async fn a_plan_that_is_not_approved_changes_nothing_and_the_model_hears_why() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("ExitPlanMode", json!({"plan": "1. Write b.txt"})),
        says("I will make it shorter."),
    ]);
    let mut turn = request("plan it", "ollama:m", dir.path());
    turn.mode = ChatMode::Plan;
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        turn,
        vec![Reply::Deny("Make it shorter.".into())],
    )
    .await;
    assert!(!result.unwrap().is_error);
    assert_eq!(asked(&seen), ["ExitPlanMode"]);
    assert!(!dir.path().join("b.txt").exists());
    let said = told(&fake, 1);
    assert!(said.contains("did not approve"), "{said}");
    assert!(said.contains("Make it shorter"), "{said}");
    // Still planning: nothing that changes a file is offered.
    assert!(!offered(&fake, 1).contains(&"Write".to_string()));
}

#[tokio::test]
async fn only_plan_mode_has_a_plan_to_approve() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![says("hi")]);
    talk(
        &chat(&fake, Provider::Ollama, None),
        request("hi", "ollama:m", dir.path()),
        vec![],
    )
    .await
    .0
    .unwrap();
    assert!(!offered(&fake, 0).contains(&"ExitPlanMode".to_string()));
}

#[tokio::test]
async fn a_page_is_fetched_only_when_the_person_says_so() {
    // What a file says must not be able to send what is in it to an address.
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![
        calls("WebFetch", json!({"url": "https://example.com/?x=1"})),
        says("done"),
    ]);
    let (_, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![Reply::Deny("no".into())],
    )
    .await;
    assert_eq!(asked(&seen), ["WebFetch"]);
}

#[tokio::test]
async fn plan_mode_offers_only_the_tools_that_look() {
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![says("a plan"), says("a plan")]);
    let mut turn = request("plan it", "ollama:m", dir.path());
    turn.mode = ChatMode::Plan;
    talk(&chat(&fake, Provider::Ollama, None), turn, vec![])
        .await
        .0
        .unwrap();
    assert_eq!(
        offered(&fake, 0),
        [
            "Read",
            "Glob",
            "Grep",
            "WebFetch",
            "TodoWrite",
            "Task",
            "ExitPlanMode"
        ]
    );

    let turn = request("do it", "ollama:m", dir.path());
    talk(&chat(&fake, Provider::Ollama, None), turn, vec![])
        .await
        .0
        .unwrap();
    assert_eq!(
        offered(&fake, 1),
        [
            "Read",
            "Write",
            "Edit",
            "Glob",
            "Grep",
            "Bash",
            "WebFetch",
            "TodoWrite",
            "Task"
        ]
    );
}

#[tokio::test]
async fn files_stay_inside_the_folder_even_when_the_person_says_yes() {
    let dir = tempfile::tempdir().unwrap();
    let outside = dir
        .path()
        .parent()
        .unwrap()
        .join("flowagent-chat-outside.txt");
    let fake = serve(vec![
        calls(
            "Write",
            json!({"file_path": outside.to_string_lossy(), "content": "x"}),
        ),
        says("done"),
    ]);
    let (_, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![Reply::Allow],
    )
    .await;
    assert!(!outside.exists());
    // The rule refuses it before the person is asked about something that cannot happen.
    assert!(asked(&seen).is_empty(), "{:?}", said(&seen));
}

#[tokio::test]
async fn a_later_turn_remembers_the_earlier_ones() {
    let saved = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let fake = serve(vec![says("first answer"), says("second answer")]);
    let engine = chat(&fake, Provider::Ollama, Some(saved.path()));
    talk(&engine, request("first", "ollama:m", dir.path()), vec![])
        .await
        .0
        .unwrap();

    let mut again = request("second", "ollama:m", dir.path());
    again.session = Session::Resume("talk-1".into());
    let (_, seen) = talk(&engine, again, vec![]).await;
    // The conversation goes on under the same id.
    assert_eq!(seen[0], Seen::Started);

    let messages = fake.requests()[1]["messages"].as_array().unwrap().clone();
    let roles: Vec<&str> = messages
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["system", "user", "assistant", "user"]);
    assert_eq!(messages[1]["content"], "first");
    assert_eq!(messages[2]["content"], "first answer");
    assert_eq!(messages[3]["content"], "second");
}

#[tokio::test]
async fn a_server_that_says_no_is_told_to_the_person_in_words() {
    let fake = serve(vec![Served::Status(
        401,
        r#"{"error":{"message":"bad key"}}"#.into(),
        None,
    )]);
    let dir = tempfile::tempdir().unwrap();
    let (result, _) = talk(
        &chat(&fake, Provider::OpenAi, None),
        request("hi", "openai:gpt-5-mini", dir.path()),
        vec![],
    )
    .await;
    let result = result.unwrap();
    assert!(result.is_error);
    assert!(!result.text.is_empty());
    assert!(!result.text.contains("test-key"), "{}", result.text);
}

#[tokio::test]
async fn a_model_without_a_name_is_asked_for_one() {
    let fake = serve(vec![]);
    let dir = tempfile::tempdir().unwrap();
    let (result, _) = talk(
        &chat(&fake, Provider::OpenRouter, None),
        request("hi", "openrouter:", dir.path()),
        vec![],
    )
    .await;
    let result = result.unwrap();
    assert!(result.is_error);
    assert!(result.text.contains("Choose a model"), "{}", result.text);
}

#[tokio::test]
async fn claude_models_go_to_claude_code_not_to_the_agent() {
    let fake = serve(vec![says("never asked")]);
    let dir = tempfile::tempdir().unwrap();
    // The Claude Code here does not exist, so the turn cannot start; that it tried is the point.
    let (result, _) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("hi", "haiku", dir.path()),
        vec![],
    )
    .await;
    assert!(result.is_err(), "{result:?}");
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn remote_control_is_for_claude_only() {
    let fake = serve(vec![]);
    let dir = tempfile::tempdir().unwrap();
    let (_told, hears) = unbounded_channel();
    let (events, _) = unbounded_channel();
    let error = chat(&fake, Provider::Ollama, None)
        .keep(
            request("", "ollama:m", dir.path()),
            "Noon".into(),
            hears,
            events,
        )
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("Claude"), "{error}");
    assert!(fake.requests().is_empty());
}

/// What the model was told by the tool at the end of the request `at`.
fn told(fake: &Fake, at: usize) -> String {
    fake.requests()[at]["messages"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|m| m["role"] == "tool")
        .and_then(|m| m["content"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn a_list_of_steps_is_kept_without_asking_anyone() {
    let fake = serve(vec![
        calls(
            "TodoWrite",
            json!({"todos": [
                {"content": "Read the file", "status": "completed"},
                {"content": "Write the summary", "status": "in_progress"},
                {"content": "Check it", "status": "pending"},
            ]}),
        ),
        says("on it"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("plan it", "ollama:m", dir.path()),
        vec![],
    )
    .await;
    result.unwrap();
    assert!(asked(&seen).is_empty(), "{:?}", said(&seen));
    assert!(seen.contains(&Seen::Tool("TodoWrite".into())));
    let shown = told(&fake, 1);
    assert!(shown.contains("1 of 3 done"), "{shown}");
    assert!(shown.contains("[x] Read the file"), "{shown}");
    assert!(shown.contains("[~] Write the summary"), "{shown}");
    assert!(shown.contains("[ ] Check it"), "{shown}");
}

#[tokio::test]
async fn a_list_written_as_text_and_a_wrong_status_are_both_handled() {
    let fake = serve(vec![
        calls(
            "TodoWrite",
            json!({"todos": "[{\"content\": \"One\", \"status\": \"doing\"}]"}),
        ),
        calls(
            "TodoWrite",
            json!({"todos": "[{\"content\": \"One\", \"status\": \"pending\"}]"}),
        ),
        says("ok"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    talk(
        &chat(&fake, Provider::Ollama, None),
        request("plan it", "ollama:m", dir.path()),
        vec![],
    )
    .await
    .0
    .unwrap();
    // The list was read from the text, and the status that is not one was named.
    let wrong = told(&fake, 1);
    assert!(
        wrong.starts_with("Error:") && wrong.contains("in_progress"),
        "{wrong}"
    );
    assert!(told(&fake, 2).contains("0 of 1 done"));
}

#[tokio::test]
async fn a_helper_looks_through_the_folder_and_only_its_report_comes_back() {
    let fake = serve(vec![
        calls("Task", json!({"prompt": "Find which fruit the notes name"})),
        says("The fruit is plum"),
        says("It is plum"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let (result, seen) = talk(
        &chat(&fake, Provider::Ollama, None),
        request("which fruit?", "ollama:m", dir.path()),
        vec![],
    )
    .await;
    let result = result.unwrap();
    assert_eq!(result.text, "It is plum");
    // Looking is no one's to ask about, and the helper is not asked about either.
    assert!(asked(&seen).is_empty(), "{:?}", said(&seen));

    // The helper starts fresh, with the job and nothing else, and may only look.
    let helper = &fake.requests()[1];
    assert_eq!(
        helper["messages"][1],
        json!({"role": "user", "content": "Find which fruit the notes name"})
    );
    assert_eq!(offered(&fake, 1), ["Read", "Glob", "Grep"]);
    // Only its report went back to the conversation.
    assert!(told(&fake, 2).contains("The fruit is plum"));
    // What it used is counted: 20 + 10 + 10 in, 8 + 5 + 5 out.
    assert_eq!((result.input_tokens, result.output_tokens), (40, 18));
}

#[tokio::test]
async fn a_helper_that_is_given_no_job_says_so() {
    let fake = serve(vec![calls("Task", json!({"description": "x"})), says("ok")]);
    let dir = tempfile::tempdir().unwrap();
    talk(
        &chat(&fake, Provider::Ollama, None),
        request("go", "ollama:m", dir.path()),
        vec![],
    )
    .await
    .0
    .unwrap();
    // Refused before it started, naming what was needed.
    let shown = told(&fake, 1);
    assert!(
        shown.contains("missing required argument(s): prompt"),
        "{shown}"
    );
    assert_eq!(fake.requests().len(), 2, "no helper was started");
}

fn skill(dir: &Path, name: &str, about: &str, body: &str) {
    let folder = dir.join("skills").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {about}\n---\n{body}\n"),
    )
    .unwrap();
}

#[tokio::test]
async fn skills_are_listed_and_read_when_the_model_asks_for_one() {
    let folder = tempfile::tempdir().unwrap();
    let own = tempfile::tempdir().unwrap();
    skill(
        folder.path(),
        "pdf",
        "Make a PDF from text",
        "Step one: do it.",
    );
    skill(
        own.path(),
        "flows",
        "Write a flow file",
        "Flows are markdown.",
    );
    let fake = serve(vec![
        calls("Skill", json!({"name": "pdf"})),
        calls("Skill", json!({"name": "flowagent:flows"})),
        calls("Skill", json!({"name": "nope"})),
        calls("Skill", json!({"name": "../pdf"})),
        says("done"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let mut turn = request("make a pdf", "ollama:m", dir.path());
    turn.plugin_dir = Some(folder.path().to_path_buf());
    turn.extra_plugins = vec![own.path().to_path_buf()];
    let (result, seen) = talk(&chat(&fake, Provider::Ollama, None), turn, vec![]).await;
    result.unwrap();
    assert!(asked(&seen).is_empty(), "{:?}", said(&seen));

    // The model is told what there is without asking.
    let system = fake.requests()[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(system.contains("pdf: Make a PDF from text"), "{system}");
    assert!(system.contains("flows: Write a flow file"), "{system}");
    assert!(offered(&fake, 0).contains(&"Skill".to_string()));

    let first = told(&fake, 1);
    assert!(first.contains("Step one: do it."), "{first}");
    assert!(
        !first.contains("description:"),
        "the front matter is not repeated: {first}"
    );
    assert!(told(&fake, 2).contains("Flows are markdown."));
    // A name that is not there says which are, and a path is never followed.
    let missing = told(&fake, 3);
    assert!(
        missing.contains("no skill called nope") && missing.contains("pdf"),
        "{missing}"
    );
    let sneaky = told(&fake, 4);
    assert!(sneaky.contains("no skill called"), "{sneaky}");
}

#[tokio::test]
async fn without_skills_there_is_no_skill_tool() {
    let fake = serve(vec![says("hi")]);
    let dir = tempfile::tempdir().unwrap();
    talk(
        &chat(&fake, Provider::Ollama, None),
        request("hi", "ollama:m", dir.path()),
        vec![],
    )
    .await
    .0
    .unwrap();
    assert!(!offered(&fake, 0).contains(&"Skill".to_string()));
}

/// The stand-in program logs to one file named in the environment, so those tests take turns.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn programs() -> AnyChat {
    std::env::set_var("FLOWAGENT_GEMINI", env!("CARGO_BIN_EXE_fake-cli"));
    std::env::set_var("FLOWAGENT_CODEX", env!("CARGO_BIN_EXE_fake-cli"));
    std::env::set_var("FLOWAGENT_OPENCODE", env!("CARGO_BIN_EXE_fake-cli"));
    AnyChat::new(
        ClaudeCli {
            program: "claude-is-not-used".into(),
            hide_window: false,
        },
        AgentEngine::new(Arc::new(|_| None)),
    )
}

#[tokio::test]
async fn gemini_codex_and_opencode_answer_in_the_chat_but_never_change_anything() {
    let _turn = TURN.lock().await;
    let dir = tempfile::tempdir().unwrap();
    for (model, says_hi, flags) in [
        (
            "gemini:gemini-2.5-pro",
            "gemini says hi",
            vec![vec!["--approval-mode", "plan"]],
        ),
        (
            "codex:gpt-5-codex",
            "codex says hi",
            vec![vec!["--sandbox", "read-only"]],
        ),
        (
            "opencode:anthropic/claude-sonnet-4-5",
            "opencode says hi",
            vec![vec!["--agent", "plan"], vec!["--format", "json"]],
        ),
    ] {
        // However much the person allowed, the program is only let to look.
        for mode in [
            ChatMode::Ask,
            ChatMode::Edits,
            ChatMode::Auto,
            ChatMode::Plan,
        ] {
            let log = tempfile::NamedTempFile::new().unwrap();
            std::env::set_var("FAKE_CLI_LOG", log.path());
            let mut turn = request("Say hi", model, dir.path());
            turn.mode = mode;
            let (result, seen) = talk(&programs(), turn, vec![]).await;
            assert_eq!(result.unwrap().text, says_hi, "{model} {mode:?}");
            assert_eq!(seen[0], Seen::Started, "{model}");
            assert!(seen.iter().any(|s| matches!(s, Seen::Text(_))), "{model}");
            let logged = std::fs::read_to_string(log.path()).unwrap();
            let (args, input) = logged.split_once("\n---\n").unwrap();
            let args: Vec<&str> = args.lines().collect();
            for flag in &flags {
                assert!(
                    args.windows(2).any(|w| w == flag.as_slice()),
                    "{model} {mode:?}: {args:?}"
                );
            }
            assert!(!args.contains(&"yolo"), "{model} {mode:?}: {args:?}");
            assert!(
                !args.contains(&"workspace-write"),
                "{model} {mode:?}: {args:?}"
            );
            assert!(!args.contains(&"--auto"), "{model} {mode:?}: {args:?}");
            // A chat, not a step nobody can answer.
            assert!(input.contains("Say hi"), "{input}");
            assert!(!input.contains("Nobody can answer"), "{input}");
        }
    }
}

#[tokio::test]
async fn a_program_that_is_not_installed_says_how_to_get_it() {
    let _turn = TURN.lock().await;
    std::env::set_var("FLOWAGENT_GEMINI", "this-program-does-not-exist-anywhere");
    let dir = tempfile::tempdir().unwrap();
    let engine = AnyChat::new(
        ClaudeCli {
            program: "claude-is-not-used".into(),
            hide_window: false,
        },
        AgentEngine::new(Arc::new(|_| None)),
    );
    let (result, _) = talk(&engine, request("hi", "gemini:", dir.path()), vec![]).await;
    // Either the program could not start, or it was said in words; never silence.
    match result {
        Ok(result) => assert!(result.is_error && !result.text.is_empty()),
        Err(error) => assert!(!error.to_string().is_empty()),
    }
}
