//! Hooks run code with no permission asked, so they stay off everywhere but in
//! a run that loads the app's own hooked plugin without the person's settings.

use flow_runner::*;
use serde_json::Value;

fn hooked() -> Option<Hooked> {
    Some(Hooked {
        plugin: "saver".into(),
        env: vec![("FA_HOOKED".into(), "yes".into())],
    })
}

fn settings(args: &[String]) -> Value {
    let at = args.iter().position(|a| a == "--settings").unwrap();
    serde_json::from_str(&args[at + 1]).unwrap()
}

fn plugins(args: &[String]) -> Vec<&str> {
    args.windows(2)
        .filter(|pair| pair[0] == "--plugin-dir")
        .map(|pair| pair[1].as_str())
        .collect()
}

fn step(user_settings: bool, hooked: Option<Hooked>) -> Vec<String> {
    build_args(&ClaudeRequest {
        prompt: "hi".into(),
        user_settings,
        hooked,
        ..Default::default()
    })
}

fn chat(user_settings: bool, hooked: Option<Hooked>) -> Vec<String> {
    chat_args(&ChatRequest {
        message: "hi".into(),
        user_settings,
        hooked,
        ..Default::default()
    })
}

#[test]
fn a_hooked_plugin_is_the_only_way_hooks_run() {
    for args in [step(false, hooked()), chat(false, hooked())] {
        assert_eq!(plugins(&args), ["saver"]);
        assert!(settings(&args)["disableAllHooks"].is_null());
        // A skill still cannot run commands of its own.
        assert_eq!(settings(&args)["disableSkillShellExecution"], true);
    }
    // Claude Code's own skills still stay away from a chat without the setup.
    assert_eq!(
        settings(&chat(false, hooked()))["disableBundledSkills"],
        true
    );
    for args in [step(false, None), chat(false, None)] {
        assert!(plugins(&args).is_empty());
        assert_eq!(settings(&args)["disableAllHooks"], true);
    }
}

#[test]
fn the_persons_settings_bring_their_own_hooks_so_none_run() {
    for args in [step(true, hooked()), chat(true, hooked())] {
        assert!(plugins(&args).is_empty());
        assert_eq!(settings(&args)["disableAllHooks"], true);
    }
}

fn fake() -> ClaudeCli {
    ClaudeCli {
        program: env!("CARGO_BIN_EXE_fake-claude").into(),
        hide_window: false,
    }
}

/// What the stand-in found in its environment, for a step.
async fn seen(user_settings: bool) -> String {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let request = ClaudeRequest {
        prompt: "hooked".into(),
        user_settings,
        hooked: hooked(),
        ..Default::default()
    };
    fake().run(request, tx).await.unwrap().text
}

#[tokio::test]
async fn the_hooks_environment_comes_with_them_or_not_at_all() {
    let on = seen(false).await;
    // Claude's own folder comes first, so the hooks start this same Claude.
    let own = std::path::Path::new(env!("CARGO_BIN_EXE_fake-claude"))
        .parent()
        .unwrap();
    assert_eq!(on, format!("yes {}", own.display()));
    assert!(seen(true).await.starts_with("unset "));
}
