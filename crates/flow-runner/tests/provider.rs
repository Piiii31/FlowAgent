use flow_runner::{join_model, split_model, Provider, Reach};

fn target(model: &str) -> (Provider, Option<String>) {
    let target = split_model(Some(model));
    (target.provider, target.model)
}

#[test]
fn a_name_without_a_provider_is_claude_so_old_flows_still_work() {
    assert_eq!(target("opus"), (Provider::Claude, Some("opus".into())));
    assert_eq!(
        target("claude-sonnet-5-5"),
        (Provider::Claude, Some("claude-sonnet-5-5".into()))
    );
    assert_eq!(target("opus[1m]").0, Provider::Claude);
    let none = split_model(None);
    assert_eq!((none.provider, none.model), (Provider::Claude, None));
    assert_eq!(split_model(Some("  ")).model, None);
}

#[test]
fn a_provider_before_the_colon_picks_who_answers() {
    assert_eq!(
        target("gemini:2.5-pro"),
        (Provider::Gemini, Some("2.5-pro".into()))
    );
    assert_eq!(
        target("codex:gpt-5-codex"),
        (Provider::Codex, Some("gpt-5-codex".into()))
    );
    assert_eq!(
        target("openrouter:anthropic/claude-sonnet-4"),
        (
            Provider::OpenRouter,
            Some("anthropic/claude-sonnet-4".into())
        )
    );
    // OpenCode names a model as its company and the model, which keeps its slash.
    assert_eq!(
        target("opencode:anthropic/claude-sonnet-4-5"),
        (
            Provider::OpenCode,
            Some("anthropic/claude-sonnet-4-5".into())
        )
    );
    // Upper case in front of the colon still counts.
    assert_eq!(target("Gemini:flash").0, Provider::Gemini);
}

#[test]
fn only_the_first_colon_counts_so_a_model_keeps_its_tag() {
    assert_eq!(
        target("ollama:llama3.1:8b"),
        (Provider::Ollama, Some("llama3.1:8b".into()))
    );
}

#[test]
fn a_provider_with_no_model_means_its_own_default() {
    assert_eq!(target("gemini:"), (Provider::Gemini, None));
    assert_eq!(
        target("claude:opus"),
        (Provider::Claude, Some("opus".into()))
    );
}

#[test]
fn a_word_that_is_not_a_provider_stays_in_the_model_name() {
    assert_eq!(
        target("foo:bar"),
        (Provider::Claude, Some("foo:bar".into()))
    );
}

#[test]
fn joining_undoes_splitting() {
    for name in ["opus", "gemini:2.5-pro", "ollama:llama3.1:8b", "local:qwen"] {
        let t = split_model(Some(name));
        assert_eq!(
            join_model(t.provider, t.model.as_deref()).as_deref(),
            Some(name)
        );
    }
    assert_eq!(join_model(Provider::Claude, None), None);
    assert_eq!(
        join_model(Provider::Gemini, None).as_deref(),
        Some("gemini:")
    );
}

#[test]
fn every_provider_is_known_by_its_own_id() {
    for provider in Provider::ALL {
        assert_eq!(Provider::from_id(provider.id()), Some(provider));
    }
    assert_eq!(Provider::from_id("nobody"), None);
}

#[test]
fn programs_and_servers_are_told_apart() {
    for provider in [
        Provider::Claude,
        Provider::Gemini,
        Provider::Codex,
        Provider::OpenCode,
    ] {
        assert_eq!(provider.reach(), Reach::Program);
        assert!(provider.program().is_some());
        assert!(provider.address().is_none());
    }
    for provider in Provider::ALL
        .into_iter()
        .filter(|p| p.reach() == Reach::Server)
    {
        let address = provider.address().expect("a server has an address");
        assert!(address.starts_with("http"), "{address}");
        assert!(provider.program().is_none());
    }
}

#[test]
fn only_what_runs_on_this_computer_is_free_and_only_clouds_need_a_key() {
    assert!(Provider::Ollama.is_local() && !Provider::Ollama.needs_key());
    assert!(Provider::LmStudio.is_local() && Provider::Local.is_local());
    assert!(Provider::Groq.needs_key() && !Provider::Groq.is_local());
    assert!(!Provider::Claude.is_local() && !Provider::Claude.needs_key());
    // A key is never sent over plain http to a cloud.
    for provider in Provider::ALL.into_iter().filter(|p| p.needs_key()) {
        assert!(provider.address().unwrap().starts_with("https://"));
    }
}
