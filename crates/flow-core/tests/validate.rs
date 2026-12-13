use std::collections::BTreeMap;

use flow_core::*;

fn flow(graph: &str) -> Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: t\ninputs:\n  topic: {{ type: text }}\n---\n```flow\n{graph}\n```\n"
    ))
    .unwrap()
}

fn errors(graph: &str) -> Vec<ValidationError> {
    validate(&flow(graph)).unwrap_err()
}

#[test]
fn render_is_single_pass() {
    let inputs: BTreeMap<String, String> = [("t".to_string(), "{{a.output}}".to_string())].into();
    let outputs: BTreeMap<String, String> = [("a".to_string(), "SECRET".to_string())].into();
    assert_eq!(
        render("x {{ inputs.t }}", &inputs, &outputs, &Default::default()).unwrap(),
        "x {{a.output}}"
    );
}

#[test]
fn render_unknown_is_error() {
    assert!(render(
        "{{nope.output}}",
        &Default::default(),
        &Default::default(),
        &Default::default()
    )
    .is_err());
}

#[test]
fn other_braces_are_literal_text() {
    let text = "Write {{ user.name }} and {{{x}}} in Vue";
    assert_eq!(
        render(
            text,
            &Default::default(),
            &Default::default(),
            &Default::default()
        )
        .unwrap(),
        text
    );
    assert!(refs(text).is_empty());
    assert_eq!(
        refs("{{inputs.a}} {{ b.output }}"),
        vec![Ref::Input("a".into()), Ref::Output("b".into())]
    );
    assert!(validate(&flow(
        "nodes: [{id: a, type: agent, prompt: 'Vue {{ user.name }}'}]"
    ))
    .is_ok());
}

#[test]
fn near_miss_placeholders_are_errors() {
    for typo in ["{{a.outptu}}", "{{ a }}", "{{topic}}", "{{inputs.}}"] {
        let e = errors(&format!(
            "nodes: [{{id: a, type: agent, prompt: x}}, {{id: b, type: agent, prompt: '{typo}'}}]\nedges: [a -> b]"
        ));
        assert!(
            matches!(e[0], ValidationError::BadTemplate { .. }),
            "{typo}: {e:?}"
        );
    }
}

#[test]
fn rejects_unknown_edge_and_duplicates() {
    let e = errors("nodes: [{id: a, type: agent, prompt: x},{id: a, type: agent, prompt: y},{id: b, type: agent, prompt: z}]\nedges: [a -> b, b -> a, a -> ghost]");
    assert!(e
        .iter()
        .any(|e| matches!(e, ValidationError::DuplicateId(_))));
    assert!(e
        .iter()
        .any(|e| matches!(e, ValidationError::UnknownEdgeEnd(_))));
}

#[test]
fn rejects_cycle_and_names_it() {
    let e = errors("nodes: [{id: a, type: agent, prompt: x},{id: b, type: agent, prompt: y}]\nedges: [a -> b, b -> a]");
    assert!(e.iter().any(|e| matches!(e, ValidationError::Cycle(_))));
    assert!(e[0].to_string().contains("a, b"), "{}", e[0]);
}

#[test]
fn output_ref_must_be_upstream() {
    let e = errors("nodes: [{id: a, type: agent, prompt: '{{b.output}} {{inputs.nope}} {{zz.output}}'},{id: b, type: agent, prompt: y}]\nedges: [a -> b]");
    assert!(e
        .iter()
        .any(|e| matches!(e, ValidationError::NotUpstream { .. })));
    assert!(e
        .iter()
        .any(|e| matches!(e, ValidationError::UnknownInput { .. })));
    assert!(e
        .iter()
        .any(|e| matches!(e, ValidationError::UnknownNodeRef { .. })));
}

#[test]
fn rejects_empty_flow_bad_ids_debates_and_loops() {
    assert_eq!(errors("nodes: []"), vec![ValidationError::EmptyFlow]);
    let e = errors("nodes: [{id: 'a b', type: agent, prompt: x},{id: inputs, type: agent, prompt: x},{id: d, type: debate, participants: [{}]},{id: l, type: loop, max_iterations: 0, until: u, body: {nodes: []}}]");
    let bad_ids = e
        .iter()
        .filter(|e| matches!(e, ValidationError::BadId(_)))
        .count();
    assert_eq!(bad_ids, 2);
    assert!(e.iter().any(|e| matches!(e, ValidationError::BadDebate(_))));
    assert!(e.iter().any(|e| matches!(e, ValidationError::BadLoop(_))));
}

#[test]
fn loop_body_sees_ancestors_of_the_loop_only() {
    let graph = |target: &str| {
        format!(
            "nodes:\n  - {{id: a, type: agent, prompt: x}}\n  - {{id: other, type: agent, prompt: x}}\n  - id: l\n    type: loop\n    max_iterations: 2\n    until: 'good as {{{{y.output}}}}'\n    body:\n      nodes:\n        - {{id: y, type: agent, prompt: '{{{{{target}.output}}}}'}}\nedges: [a -> l]"
        )
    };
    assert!(validate(&flow(&graph("a"))).is_ok());
    assert!(matches!(
        errors(&graph("other"))[0],
        ValidationError::NotUpstream { .. }
    ));
}

#[test]
fn layers_group_parallel_nodes() {
    let f = flow("nodes: [{id: s, type: agent, prompt: x},{id: b, type: agent, prompt: x},{id: c, type: agent, prompt: x},{id: g, type: agent, prompt: x}]\nedges: [s -> b, s -> c, b -> g, c -> g]");
    assert_eq!(
        layers(&f.graph).unwrap(),
        vec![vec!["s"], vec!["b", "c"], vec!["g"]]
    );
}

#[test]
fn budgets_must_be_positive_numbers() {
    for bad in ["-1", "0", ".nan", ".inf"] {
        let in_node = format!("nodes: [{{id: a, type: agent, prompt: x, budget_usd: {bad}}}]");
        assert!(
            matches!(errors(&in_node)[0], ValidationError::BadBudget(_)),
            "{bad}"
        );
        let mut whole = flow("nodes: [{id: a, type: agent, prompt: x}]");
        whole.meta.budget_usd = Some(match bad {
            ".nan" => f64::NAN,
            ".inf" => f64::INFINITY,
            n => n.parse().unwrap(),
        });
        assert!(
            matches!(
                validate(&whole).unwrap_err()[0],
                ValidationError::BadBudget(_)
            ),
            "{bad}"
        );
    }
}

#[test]
fn a_loop_body_can_use_the_last_round_and_its_notes() {
    let graph = "nodes:\n  - id: l\n    type: loop\n    max_iterations: 2\n    until: done\n    body:\n      nodes: [{id: y, type: agent, prompt: 'improve {{l.output}} using {{l.feedback}}'}]\n  - {id: after, type: agent, prompt: '{{l.output}}'}\nedges: [l -> after]";
    assert!(
        validate(&flow(graph)).is_ok(),
        "{:?}",
        validate(&flow(graph))
    );
    let values = [("l".to_string(), "notes".to_string())].into();
    assert_eq!(
        render(
            "{{l.feedback}}",
            &Default::default(),
            &Default::default(),
            &values
        )
        .unwrap(),
        "notes"
    );
    // The notes exist only inside that loop.
    let outside = graph.replace("prompt: '{{l.output}}'", "prompt: '{{l.feedback}}'");
    assert!(matches!(
        errors(&outside)[0],
        ValidationError::NotUpstream { .. }
    ));
}

#[test]
fn splits_merges_and_debates_need_something_to_work_on() {
    let one_branch = "nodes: [{id: s, type: split, mode: divide, prompt: t},{id: a, type: agent, prompt: x}]\nedges: [s -> a]";
    assert!(matches!(
        errors(one_branch)[0],
        ValidationError::BadSplit(_)
    ));
    assert!(matches!(
        errors("nodes: [{id: m, type: merge}]")[0],
        ValidationError::BadMerge(_)
    ));
    let no_topic = "nodes: [{id: d, type: debate, participants: [{}, {}]}]";
    assert!(matches!(errors(no_topic)[0], ValidationError::BadDebate(_)));
}

#[test]
fn rounds_are_limited_so_a_shared_flow_cannot_run_away() {
    let debate =
        "nodes: [{id: d, type: debate, prompt: t, participants: [{}, {}], max_rounds: 21}]";
    assert!(matches!(errors(debate)[0], ValidationError::BadDebate(_)));
    let many = format!(
        "nodes: [{{id: d, type: debate, prompt: t, participants: [{}]}}]",
        ["{}"; 9].join(", ")
    );
    assert!(matches!(errors(&many)[0], ValidationError::BadDebate(_)));
    let lp = "nodes: [{id: l, type: loop, max_iterations: 51, until: u, body: {nodes: [{id: y, type: agent, prompt: x}]}}]";
    assert!(matches!(errors(lp)[0], ValidationError::BadLoop(_)));
}

#[test]
fn nodes_can_only_use_declared_mcp_servers_with_plain_names() {
    let with = |servers: &str, node: &str| {
        let md = format!("---\nflowagent: 1\nname: t\nrequires:\n  mcp: [{servers}]\n---\n```flow\nnodes: [{node}]\n```\n");
        validate(&parse(&md).unwrap())
    };
    let server = "{name: probe, config: {command: node}}";
    assert!(with(server, "{id: a, type: agent, prompt: x, mcp: [probe]}").is_ok());
    let e = with(server, "{id: a, type: agent, prompt: x, mcp: [other]}").unwrap_err();
    assert!(matches!(e[0], ValidationError::UnknownMcp { .. }), "{e:?}");
    let e = with(
        "{name: 'a b', config: {}}",
        "{id: a, type: agent, prompt: x}",
    )
    .unwrap_err();
    assert!(matches!(e[0], ValidationError::BadMcp(_)), "{e:?}");
    let e = with(
        &format!("{server}, {server}"),
        "{id: a, type: agent, prompt: x}",
    )
    .unwrap_err();
    assert!(matches!(e[0], ValidationError::BadMcp(_)), "{e:?}");
}

#[test]
fn skill_names_are_plain_folder_names() {
    for good in ["pdf", "my-skill", "a_b.v2"] {
        assert!(flow_core::is_skill_name(good), "{good}");
    }
    for bad in [
        "", ".", "..", ".git", "a/b", "a\\b", "c:", "con", "NUL.md", "com1", "x.",
    ] {
        assert!(!flow_core::is_skill_name(bad), "{bad:?}");
    }
}

#[test]
fn a_step_with_nothing_to_do_is_reported() {
    assert_eq!(
        errors("nodes: [{id: a, type: agent, prompt: '  '}]"),
        vec![ValidationError::EmptyPrompt("a".into())]
    );
    assert_eq!(
        errors(
            "nodes: [{id: l, type: loop, max_iterations: 2, until: '', body: {nodes: [{id: b, type: agent, prompt: x}]}}]"
        ),
        vec![ValidationError::EmptyGoal("l".into())]
    );
}

#[test]
fn a_flow_step_needs_steps_inside() {
    let e = errors("nodes: [{id: g, type: flow, body: {nodes: []}}]");
    assert!(matches!(e[..], [ValidationError::BadFlowStep(_)]), "{e:?}");
}

#[test]
fn steps_inside_a_flow_step_see_what_came_before_it_only() {
    let graph = |target: &str| {
        format!("nodes:\n  - {{id: a, type: agent, prompt: x}}\n  - {{id: other, type: agent, prompt: x}}\n  - id: g\n    type: flow\n    body:\n      nodes: [{{id: y, type: agent, prompt: '{{{{{target}.output}}}}'}}]\nedges: [a -> g]")
    };
    assert!(validate(&flow(&graph("a"))).is_ok());
    // `other` does not run before it.
    assert!(validate(&flow(&graph("other"))).is_err());
}

#[test]
fn what_is_inside_a_flow_step_stays_inside() {
    // Steps after it read the flow step's result, not its parts.
    let inner = "nodes:\n  - id: g\n    type: flow\n    body:\n      nodes: [{id: y, type: agent, prompt: x}]\n  - {id: after, type: agent, prompt: '{{y.output}}'}\nedges: [g -> after]";
    assert!(validate(&flow(inner)).is_err());
    assert!(validate(&flow(&inner.replace("{{y.output}}", "{{g.output}}"))).is_ok());
}

#[test]
fn ids_stay_different_across_flow_steps() {
    let e = errors("nodes: [{id: y, type: agent, prompt: x}, {id: g, type: flow, body: {nodes: [{id: y, type: agent, prompt: x}]}}]");
    assert!(
        e.iter()
            .any(|e| matches!(e, ValidationError::DuplicateId(_))),
        "{e:?}"
    );
}

#[test]
fn only_an_app_a_step_uses_can_be_changed_by_it() {
    let md = |node: &str| {
        format!(
            "---\nflowagent: 1\nname: t\nrequires:\n  mcp: [{{name: crm, config: {{app: crm}}}}, {{name: probe, config: {{command: node}}}}]\n---\n```flow\nnodes: [{node}]\n```\n"
        )
    };
    let with = |node: &str| validate(&parse(&md(node)).unwrap());

    let allowed = "{id: a, type: agent, prompt: x, mcp: [crm], may_change: [crm]}";
    assert!(with(allowed).is_ok(), "{:?}", with(allowed));
    // It does not use it.
    let e = with("{id: a, type: agent, prompt: x, may_change: [crm]}").unwrap_err();
    assert!(matches!(e[0], ValidationError::BadChange { .. }), "{e:?}");
    // Not an app: what a connector may do is not ours to decide.
    let e = with("{id: a, type: agent, prompt: x, mcp: [probe], may_change: [probe]}").unwrap_err();
    assert!(matches!(e[0], ValidationError::BadChange { .. }), "{e:?}");

    let flow = parse(&md(allowed)).unwrap();
    assert_eq!(flow.meta.requires.mcp[0].app(), Some("crm"));
    assert_eq!(flow.meta.requires.mcp[1].app(), None);
    assert_eq!(parse(&to_markdown(&flow).unwrap()).unwrap(), flow);
    assert!(to_markdown(&flow).unwrap().contains("may_change"));
}

#[test]
fn only_settings_that_name_an_app_and_nothing_else_are_an_app() {
    let server = |config: serde_json::Value| McpServer {
        name: "x".into(),
        config,
    };
    assert_eq!(server(serde_json::json!({"app": "crm"})).app(), Some("crm"));
    for other in [
        serde_json::json!({"app": "crm", "command": "node"}),
        serde_json::json!({"app": 3}),
        serde_json::json!({"url": "https://example.com"}),
        serde_json::json!("crm"),
    ] {
        assert_eq!(server(other.clone()).app(), None, "{other}");
    }
}
