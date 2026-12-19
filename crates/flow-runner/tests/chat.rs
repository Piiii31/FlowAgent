use std::time::Duration;

use flow_runner::*;
use tokio::sync::mpsc::unbounded_channel;

fn fake() -> ClaudeCli {
    ClaudeCli {
        program: env!("CARGO_BIN_EXE_fake-claude").into(),
        hide_window: false,
    }
}

fn message(text: &str) -> ChatRequest {
    ChatRequest {
        message: text.into(),
        cwd: std::env::temp_dir(),
        ..Default::default()
    }
}

fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let at = args.iter().position(|arg| arg == flag)?;
    args.get(at + 1).map(String::as_str)
}

#[test]
fn every_mode_asks_the_app_and_none_skips_the_checks() {
    for (mode, expected) in [
        (ChatMode::Ask, "default"),
        (ChatMode::Edits, "acceptEdits"),
        (ChatMode::Plan, "plan"),
        (ChatMode::Auto, "auto"),
    ] {
        let args = chat_args(&ChatRequest {
            mode,
            ..message("hi")
        });
        assert_eq!(after(&args, "--permission-mode"), Some(expected));
        assert_eq!(after(&args, "--permission-prompt-tool"), Some("stdio"));
        assert_eq!(after(&args, "--input-format"), Some("stream-json"));
        // The folder's own settings could allow anything, so they are not read.
        assert_eq!(after(&args, "--setting-sources"), Some(""));
        assert!(after(&args, "--allowedTools").is_none());
        assert!(!args
            .iter()
            .any(|a| a.contains("bypass") || a.contains("dangerously")));
    }
}

#[test]
fn the_choices_made_reach_the_command() {
    let args = chat_args(&ChatRequest {
        model: Some("opus".into()),
        effort: Some("high".into()),
        user_settings: true,
        browser: true,
        session: Session::Resume("abc".into()),
        plugin_dir: Some("skills".into()),
        ..message("hi")
    });
    assert_eq!(after(&args, "--model"), Some("opus"));
    assert_eq!(after(&args, "--effort"), Some("high"));
    assert_eq!(after(&args, "--setting-sources"), Some("user"));
    assert_eq!(after(&args, "--resume"), Some("abc"));
    assert_eq!(after(&args, "--plugin-dir"), Some("skills"));
    assert!(after(&args, "--tools").unwrap().contains("Skill"));
    assert!(args.contains(&"--chrome".to_string()));
    assert!(!args.contains(&"--disable-slash-commands".to_string()));
}

#[test]
fn the_apps_own_skills_are_loaded_beside_the_folders() {
    let args = chat_args(&ChatRequest {
        plugin_dir: Some("folder".into()),
        extra_plugins: vec!["ours".into()],
        ..message("hi")
    });
    let dirs: Vec<&str> = args
        .windows(2)
        .filter(|pair| pair[0] == "--plugin-dir")
        .map(|pair| pair[1].as_str())
        .collect();
    assert_eq!(dirs, ["folder", "ours"]);

    // Alone, they are reason enough to offer the Skill tool.
    let alone = chat_args(&ChatRequest {
        extra_plugins: vec!["ours".into()],
        ..message("hi")
    });
    assert!(after(&alone, "--tools").unwrap().contains("Skill"));
    assert!(!alone.contains(&"--disable-slash-commands".to_string()));
}

#[test]
fn claude_codes_own_skills_come_only_with_the_persons_setup() {
    let limits = |user_settings| {
        let args = chat_args(&ChatRequest {
            user_settings,
            ..message("hi")
        });
        let settings = after(&args, "--settings").unwrap();
        serde_json::from_str::<serde_json::Value>(settings).unwrap()
    };
    assert_eq!(limits(false)["disableBundledSkills"], true);
    assert!(limits(true)["disableBundledSkills"].is_null());
    for settings in [limits(false), limits(true)] {
        assert_eq!(settings["disableAllHooks"], true);
        assert_eq!(settings["disableSkillShellExecution"], true);
    }
}

/// What an event says, for comparing.
fn words(event: ChatEvent) -> String {
    match event {
        ChatEvent::Started => "started".into(),
        ChatEvent::Text(text) => format!("text {text}"),
        ChatEvent::Tool { id, name, .. } => format!("tool {id} {name}"),
        ChatEvent::ToolDone { id, ok } => format!("done {id} {ok}"),
        ChatEvent::Ask { id, tool, .. } => format!("ask {id} {tool}"),
        ChatEvent::Context(used) => format!("context {used}"),
        ChatEvent::Window(size) => format!("window {size}"),
        ChatEvent::Remote(url) => format!("remote {url}"),
        ChatEvent::RemoteLost(why) => format!("lost {why}"),
        ChatEvent::Heard(text) => format!("heard {text}"),
        ChatEvent::Withdrawn(id) => format!("withdrawn {id}"),
        ChatEvent::Turn(result) => format!("turn {} {}", result.is_error, result.text),
    }
}

/// Runs the fake, answering each question with `reply`.
async fn converse(text: &str, reply: Reply) -> (NodeResult, Vec<String>) {
    let (tx, mut rx) = unbounded_channel();
    let claude = fake();
    let run = claude.converse(message(text), tx);
    let watch = async {
        let mut seen = Vec::new();
        while let Some(event) = rx.recv().await {
            seen.push(match event {
                ChatEvent::Ask {
                    id,
                    tool,
                    input,
                    reply: answer,
                } => {
                    let _ = answer.send(reply.clone());
                    format!("ask {id} {tool} {}", input["content"])
                }
                other => words(other),
            });
        }
        seen
    };
    let both = async { tokio::join!(run, watch) };
    let (result, seen) = tokio::time::timeout(Duration::from_secs(20), both)
        .await
        .expect("hung");
    (result.unwrap(), seen)
}

#[tokio::test]
async fn a_plain_answer_streams() {
    let (result, seen) = converse("hello", Reply::Allow).await;
    assert_eq!(result.text, "hello");
    assert_eq!(
        seen,
        ["started", "text hello", "context 1210", "window 1000000"]
    );
}

#[tokio::test]
async fn a_yes_lets_the_tool_run() {
    let (result, seen) = converse("write", Reply::Allow).await;
    // The tool's input goes back unchanged.
    assert_eq!(result.text, "allow x.txt");
    assert_eq!(
        seen,
        [
            "started",
            "tool t1 Write",
            "ask t1 Write \"hi\"",
            "done t1 true",
            "window 1000000"
        ]
    );
}

#[tokio::test]
async fn a_no_is_passed_on_with_its_reason() {
    let (result, seen) = converse("write", Reply::Deny("not now".into())).await;
    assert_eq!(result.text, "deny not now");
    assert!(seen.contains(&"done t1 false".to_string()), "{seen:?}");
}

#[tokio::test]
async fn a_question_nobody_answers_is_a_no() {
    let (tx, mut rx) = unbounded_channel();
    let claude = fake();
    let run = claude.converse(message("write"), tx);
    let watch = async { while rx.recv().await.is_some() {} };
    let both = async { tokio::join!(run, watch) };
    let (result, ()) = tokio::time::timeout(Duration::from_secs(20), both)
        .await
        .expect("hung");
    assert!(result.unwrap().text.starts_with("deny"));
}

#[tokio::test]
async fn a_request_the_app_does_not_know_is_refused_not_ignored() {
    let (result, _) = converse("other", Reply::Allow).await;
    assert_eq!(result.text, "error");
}

/// A kept conversation: what it is told goes in, what it says comes out.
struct Kept {
    told: tokio::sync::mpsc::UnboundedSender<Told>,
    events: tokio::sync::mpsc::UnboundedReceiver<ChatEvent>,
    run: tokio::task::JoinHandle<Result<(), EngineError>>,
}

fn keep(name: &str) -> Kept {
    let (told, hear) = unbounded_channel();
    let (tell, events) = unbounded_channel();
    let name = name.to_string();
    let run = tokio::spawn(async move { fake().keep(message(""), name, hear, tell).await });
    Kept { told, events, run }
}

impl Kept {
    fn say(&self, message: &str, mode: ChatMode, model: Option<&str>) {
        let told = Told::Say {
            message: message.into(),
            mode,
            model: model.map(String::from),
        };
        self.told.send(told).unwrap();
    }

    async fn next(&mut self) -> ChatEvent {
        tokio::time::timeout(Duration::from_secs(20), self.events.recv())
            .await
            .expect("hung")
            .expect("ended early")
    }

    /// Everything up to the end of the turn, in words.
    async fn turn(&mut self) -> Vec<String> {
        let mut seen = Vec::new();
        loop {
            let event = self.next().await;
            let end = matches!(event, ChatEvent::Turn(_));
            seen.push(words(event));
            if end {
                return seen;
            }
        }
    }

    async fn ended(self) -> Result<(), EngineError> {
        tokio::time::timeout(Duration::from_secs(20), self.run)
            .await
            .expect("hung")
            .unwrap()
    }
}

#[tokio::test]
async fn remote_control_gives_the_address_and_stays_until_turned_off() {
    let mut kept = keep("work");
    assert_eq!(
        words(kept.next().await),
        "remote https://claude.ai/code/session_test"
    );

    kept.told.send(Told::Off).unwrap();

    kept.ended().await.unwrap();
}

/// Whoever signs in could still reach a Claude that stayed behind.
#[tokio::test]
async fn a_claude_that_will_not_end_is_ended() {
    let mut kept = keep("stubborn");
    kept.next().await;

    kept.told.send(Told::Off).unwrap();

    // The stand-in would stay for a minute; `ended` gives up well before that.
    kept.ended().await.unwrap();
}

#[tokio::test]
async fn a_refusal_of_remote_control_says_why() {
    let kept = keep("refuse");

    let error = kept.ended().await.unwrap_err().to_string();

    assert!(error.contains("claude.ai"), "{error}");
}

#[tokio::test]
async fn one_claude_answers_turn_after_turn() {
    let mut kept = keep("work");
    kept.next().await;

    for text in ["one", "two"] {
        kept.say(text, ChatMode::Ask, None);
        let seen = kept.turn().await;
        assert_eq!(
            seen,
            [
                "started".to_string(),
                format!("text {text}"),
                "context 1210".into(),
                "window 1000000".into(),
                format!("turn false {text}"),
            ]
        );
    }
}

#[tokio::test]
async fn what_is_typed_on_another_device_is_heard_and_your_own_is_not_twice() {
    let mut kept = keep("work");
    kept.next().await;

    kept.say("phone", ChatMode::Ask, None);
    let seen = kept.turn().await;

    let heard: Vec<&String> = seen.iter().filter(|s| s.starts_with("heard")).collect();
    assert_eq!(heard, ["heard from my phone"]);
}

#[tokio::test]
async fn a_question_answered_elsewhere_is_withdrawn_and_not_answered_twice() {
    let mut kept = keep("work");
    kept.next().await;
    kept.say("write", ChatMode::Ask, None);

    let mut held = None;
    loop {
        match kept.next().await {
            ChatEvent::Ask { reply, .. } => held = Some(reply),
            ChatEvent::Withdrawn(id) => {
                assert_eq!(id, "t1");
                break;
            }
            _ => {}
        }
    }
    let _ = held.expect("asked first").send(Reply::Allow);
    kept.turn().await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    kept.say("answers", ChatMode::Ask, None);

    // The fake counts the answers it was sent for what it had withdrawn.
    assert!(kept.turn().await.contains(&"text stray 0".to_string()));
}

#[tokio::test]
async fn stopping_a_turn_leaves_the_conversation_open() {
    let mut kept = keep("work");
    kept.next().await;
    kept.say("wait", ChatMode::Ask, None);
    while !matches!(kept.next().await, ChatEvent::Started) {}

    kept.told.send(Told::Interrupt).unwrap();
    assert_eq!(kept.turn().await.last().unwrap(), "turn true ");

    kept.say("again", ChatMode::Ask, None);
    assert!(kept.turn().await.contains(&"text again".to_string()));
}

#[tokio::test]
async fn a_change_of_mode_or_model_reaches_claude_before_the_message() {
    let mut kept = keep("work");
    kept.next().await;

    kept.say("how", ChatMode::Plan, Some("opus"));

    assert!(kept.turn().await.contains(&"text plan opus".to_string()));
}

#[test]
fn the_flow_connector_is_given_by_address_and_only_looking_is_let_through() {
    let config = r#"{"mcpServers":{"noon":{"type":"http","url":"http://127.0.0.1:1/mcp"}}}"#;
    let args = chat_args(&ChatRequest {
        mcp_config: Some(config.into()),
        looking: vec![
            "mcp__noon__list_flows".into(),
            "mcp__noon__read_flow".into(),
        ],
        ..message("hi")
    });
    assert_eq!(after(&args, "--mcp-config"), Some(config));
    assert_eq!(
        after(&args, "--allowedTools"),
        Some("mcp__noon__list_flows,mcp__noon__read_flow")
    );
    // Other connectors stay out, and every other tool is still asked about.
    assert!(args.contains(&"--strict-mcp-config".to_string()));
    assert_eq!(after(&args, "--permission-prompt-tool"), Some("stdio"));
}

#[tokio::test]
async fn the_connectors_secret_reaches_claude_in_a_file_and_not_on_the_command_line() {
    // Every program on the computer can read another's command line.
    let config = r#"{"mcpServers":{"noon":{"headers":{"Authorization":"Bearer secret"}}}}"#;
    let (events, _kept) = unbounded_channel();
    let request = ChatRequest {
        mcp_config: Some(config.into()),
        ..message("settings")
    };

    let done = fake().converse(request, events).await.unwrap();

    assert_eq!(done.text, format!("in a file: {config}"));
}

#[test]
fn without_flow_tools_nothing_is_added() {
    let args = chat_args(&message("hi"));
    assert!(!args.contains(&"--mcp-config".to_string()));
    assert!(!args.contains(&"--allowedTools".to_string()));
}
