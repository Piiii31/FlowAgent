use flow_core::*;

const FLOW: &str = r#"---
flowagent: 1
name: Demo
description: d
inputs:
  topic: { type: text, required: true }
permissions: [Read]
budget_usd: 0.5
---
# Demo
Readable text.

```flow
nodes:
  - { id: a, type: agent, model: haiku, prompt: "About {{inputs.topic}}" }
  - id: d
    type: debate
    participants: [{model: sonnet}, {model: opus}]
    max_rounds: 3
    stop: agreement
  - id: l
    type: loop
    max_iterations: 2
    until: it is short
    body:
      nodes: [{ id: x, type: agent, prompt: "shorten {{d.output}}" }]
      edges: []
edges: [ a -> d, d -> l ]
```
"#;

#[test]
fn parses_nodes_edges_and_meta() {
    let f = parse(FLOW).unwrap();
    assert_eq!(f.meta.name, "Demo");
    assert_eq!(f.meta.budget_usd, Some(0.5));
    assert_eq!(f.graph.nodes.len(), 3);
    assert!(matches!(f.graph.nodes[1].kind, NodeKind::Debate(ref d) if d.participants.len() == 2));
    assert_eq!(
        f.graph.edges[0],
        Edge {
            from: "a".into(),
            to: "d".into()
        }
    );
    assert!(f.body.contains("Readable text."));
    assert!(!f.body.contains("nodes:"));
}

#[test]
fn crlf_and_bom_parse_the_same() {
    let win = format!("\u{feff}{}", FLOW.replace('\n', "\r\n"));
    assert_eq!(parse(&win).unwrap(), parse(FLOW).unwrap());
}

#[test]
fn round_trips_including_fences_in_prompts() {
    let mut f = parse(FLOW).unwrap();
    if let NodeKind::Agent(a) = &mut f.graph.nodes[0].kind {
        a.prompt = "run:\n```\nls\n```\ndone".into();
    }
    assert_eq!(parse(&to_markdown(&f).unwrap()).unwrap(), f);
}

#[test]
fn unknown_node_key_is_named() {
    let e = parse(&FLOW.replace("model: haiku", "modle: haiku"))
        .unwrap_err()
        .to_string();
    assert!(e.contains("modle"), "{e}");
}

#[test]
fn structural_errors() {
    assert!(matches!(parse("# hi"), Err(ParseError::MissingFrontMatter)));
    assert!(matches!(
        parse(&FLOW.replace("```flow", "```yaml")),
        Err(ParseError::MissingFlowBlock)
    ));
    assert!(matches!(
        parse(&FLOW.replace("flowagent: 1", "flowagent: 2")),
        Err(ParseError::UnsupportedVersion(2))
    ));
    assert!(matches!(
        parse(&FLOW.replace("a -> d", "a d")),
        Err(ParseError::BadEdge(_))
    ));
}

#[test]
fn a_flow_example_inside_tildes_is_only_text() {
    let md = FLOW.replace(
        "Readable text.",
        "Readable text.\n\n~~~\n```flow\nnodes: []\n```\n~~~",
    );
    let f = parse(&md).unwrap();
    assert_eq!(f.graph.nodes.len(), 3);
    assert!(f.body.contains("nodes: []"));
}

#[test]
fn a_flow_survives_the_trip_through_json() {
    let every_kind = "---\nflowagent: 1\nname: All\ninputs: { n: { type: url, label: L, default: d } }\nrequires: { skills: [ { repo: o/r, path: p, ref: abc } ], mcp: [ { name: m, config: { command: npx, args: [x], n: 3 } } ] }\npermissions: [Read]\nbudget_usd: 2\n---\nNotes\n\n```flow\nnodes:\n  - { id: a, type: agent, prompt: x, model: haiku, effort: low, skills: [s], mcp: [m], budget_usd: 0.5 }\n  - { id: s, type: split, mode: divide, prompt: p }\n  - { id: d, type: debate, participants: [ { model: opus, role: r }, {} ], max_rounds: 2, stop: rounds, judge_model: haiku }\n  - { id: m, type: merge, strategy: pick_best }\n  - { id: l, type: loop, max_iterations: 3, until: u, body: { nodes: [ { id: y, type: agent, prompt: z } ], edges: [] } }\n  - { id: c, type: checkpoint, message: ok }\nedges: [ a -> s, d -> m ]\n```\n";
    for text in [FLOW, every_kind] {
        let flow = parse(text).unwrap();
        let json = serde_json::to_value(&flow).unwrap();
        assert!(json["graph"]["nodes"][0]["type"].is_string(), "{json}");
        let back: Flow = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(back, flow, "{json}");
        assert_eq!(parse(&to_markdown(&back).unwrap()).unwrap(), flow);
    }
}

const MODES: &str = r#"---
flowagent: 1
name: Modes
---
```flow
nodes:
  - { id: a, type: agent, mode: plan, browser: true, effort: "off", prompt: look }
  - { id: s, type: split, effort: low, mode: same }
  - { id: m, type: merge, effort: high }
  - id: d
    type: debate
    prompt: talk
    participants: [{ model: opus, effort: max }, { effort: medium }]
edges: [ a -> s, s -> m, m -> d ]
```
"#;

#[test]
fn new_step_keys_round_trip() {
    let flow = parse(MODES).unwrap();
    let NodeKind::Agent(agent) = &flow.graph.nodes[0].kind else {
        panic!("not an agent");
    };
    assert_eq!(agent.mode, StepMode::Plan);
    assert!(agent.browser);
    assert_eq!(agent.effort.as_deref(), Some("off"));
    let NodeKind::Merge(merge) = &flow.graph.nodes[2].kind else {
        panic!("not a merge");
    };
    assert_eq!(merge.effort.as_deref(), Some("high"));
    let NodeKind::Debate(debate) = &flow.graph.nodes[3].kind else {
        panic!("not a debate");
    };
    assert_eq!(debate.participants[0].effort.as_deref(), Some("max"));
    assert_eq!(parse(&to_markdown(&flow).unwrap()).unwrap(), flow);
}

#[test]
fn safe_mode_and_no_browser_are_not_written() {
    let text = to_markdown(&parse(FLOW).unwrap()).unwrap();
    assert!(!text.contains("mode:"), "{text}");
    assert!(!text.contains("browser"), "{text}");
}

const WITH_FLOW_STEP: &str = "---\nflowagent: 1\nname: Two\n---\n# Two\n\n```flow\nnodes:\n  - id: gather\n    type: flow\n    description: Collects notes\n    body:\n      nodes:\n        - { id: notes, type: agent, prompt: take notes }\n      edges: []\n  - { id: write, type: agent, prompt: 'write {{gather.output}}' }\nedges: [ gather -> write ]\n```\n";

#[test]
fn a_flow_step_is_read_and_written_back() {
    let f = parse(WITH_FLOW_STEP).unwrap();
    let NodeKind::Flow(step) = &f.graph.nodes[0].kind else {
        panic!("{:?}", f.graph.nodes[0].kind)
    };
    assert_eq!(step.description, "Collects notes");
    assert_eq!(step.body.nodes.len(), 1);
    assert_eq!(parse(&to_markdown(&f).unwrap()).unwrap(), f);
    assert!(validate(&f).is_ok(), "{:?}", validate(&f));
}

#[test]
fn a_flow_step_without_a_description_does_not_write_an_empty_one() {
    let text = WITH_FLOW_STEP.replace("    description: Collects notes\n", "");
    let written = to_markdown(&parse(&text).unwrap()).unwrap();
    // The flow's own header keeps its line; the step writes none.
    let steps = written.split("```flow").nth(1).unwrap();
    assert!(!steps.contains("description"), "{written}");
}

#[test]
fn a_step_may_use_helpers_only_when_the_file_says_so() {
    let text = "---\nflowagent: 1\nname: H\n---\n```flow\nnodes:\n  - { id: a, type: agent, helpers: true, prompt: x }\n  - { id: b, type: agent, prompt: y }\nedges: []\n```\n";
    let flow = parse(text).unwrap();
    let helpers: Vec<bool> = flow
        .graph
        .nodes
        .iter()
        .map(|node| matches!(&node.kind, NodeKind::Agent(a) if a.helpers))
        .collect();
    assert_eq!(helpers, [true, false]);
    let written = to_markdown(&flow).unwrap();
    assert_eq!(written.matches("helpers: true").count(), 1, "{written}");
    assert!(!written.contains("helpers: false"), "{written}");
}

#[test]
fn step_limits_are_kept_when_a_flow_is_saved_and_read_again() {
    let text = "---\nflowagent: 1\nname: Limits\n---\n\n```flow\nnodes:\n  - { id: a, type: agent, prompt: x, max_turns: 12, timeout_minutes: 10, max_tool_calls: 40 }\nedges: []\n```\n";
    let flow = parse(text).unwrap();
    let again = parse(&to_markdown(&flow).unwrap()).unwrap();
    assert_eq!(again, flow);
    let json = serde_json::to_value(&flow).unwrap();
    let node = &json["graph"]["nodes"][0];
    assert_eq!(node["max_turns"], 12, "{json}");
    assert_eq!(node["timeout_minutes"], 10, "{json}");
    assert_eq!(node["max_tool_calls"], 40, "{json}");
    // A step without them says nothing about them.
    let plain = parse("---\nflowagent: 1\nname: P\n---\n\n```flow\nnodes: [{ id: a, type: agent, prompt: x }]\nedges: []\n```\n").unwrap();
    let json = serde_json::to_value(&plain).unwrap();
    assert!(
        json["graph"]["nodes"][0].get("max_turns").is_none(),
        "{json}"
    );
}

#[test]
fn file_inputs_are_kept_and_round_trip() {
    let text = FLOW.replace(
        "  topic: { type: text, required: true }",
        "  topic: { type: text, required: true }\n  photo: { type: image, label: \"Photo\" }\n  paper: { type: pdf }\n  notes: { type: file }\n  where: { type: folder }\n  either: { type: path }",
    );
    let f = parse(&text).unwrap();
    let kind = |name: &str| f.meta.inputs[name].kind;
    assert_eq!(kind("photo"), InputKind::Image);
    assert_eq!(kind("paper"), InputKind::Pdf);
    assert_eq!(kind("notes"), InputKind::File);
    assert_eq!(kind("where"), InputKind::Folder);
    assert_eq!(kind("either"), InputKind::Path);
    assert!(!InputKind::Text.is_local() && !InputKind::Url.is_local());
    for name in ["photo", "paper", "notes", "where", "either"] {
        assert!(
            kind(name).is_local(),
            "{name} is answered by dropping or choosing"
        );
    }
    assert_eq!(parse(&to_markdown(&f).unwrap()).unwrap(), f);
}

#[test]
fn an_unknown_input_kind_is_still_an_error() {
    let text = FLOW.replace("type: text, required: true", "type: video");
    assert!(parse(&text).is_err());
}

#[test]
fn an_output_step_round_trips_and_unknown_fields_are_refused() {
    let text = "---\nflowagent: 1\nname: t\n---\n```flow\nnodes:\n- id: a\n  type: agent\n  prompt: draw\n- id: shown\n  type: output\n  show: image\n  name: cat.png\nedges:\n- a -> shown\n```\n";
    let flow = parse(text).unwrap();
    let NodeKind::Output(out) = &flow.graph.nodes[1].kind else {
        panic!("not an output step");
    };
    assert_eq!(out.show, OutputShow::Image);
    assert_eq!(out.name.as_deref(), Some("cat.png"));
    assert_eq!(parse(&to_markdown(&flow).unwrap()).unwrap(), flow);
    // Plain text defaults leave the file short.
    let plain = text.replace("  show: image\n  name: cat.png\n", "");
    let again = to_markdown(&parse(&plain).unwrap()).unwrap();
    assert!(!again.contains("show:"), "{again}");
    // A word that means something else is not silently dropped.
    assert!(parse(&text.replace("show: image", "shows: image")).is_err());
    assert!(parse(&text.replace("show: image", "show: hologram")).is_err());
}

const WITH_CALL: &str = "---\nflowagent: 1\nname: Swarm\n---\n# Swarm\n\n```flow\nnodes:\n  - { id: start, type: agent, prompt: pick a topic }\n  - id: research\n    type: flow\n    calls: Research\n    with:\n      subject: '{{start.output}}'\n    body:\n      nodes:\n        - { id: research_notes, type: agent, prompt: 'study {{inputs.subject}}' }\n      edges: []\nedges: [ start -> research ]\n```\n";

#[test]
fn a_call_is_read_and_written_back() {
    let f = parse(WITH_CALL).unwrap();
    let NodeKind::Flow(step) = &f.graph.nodes[1].kind else {
        panic!("{:?}", f.graph.nodes[1].kind)
    };
    assert_eq!(step.calls.as_deref(), Some("Research"));
    assert_eq!(
        step.with
            .as_ref()
            .unwrap()
            .get("subject")
            .map(String::as_str),
        Some("{{start.output}}")
    );
    assert_eq!(parse(&to_markdown(&f).unwrap()).unwrap(), f);
    assert!(validate(&f).is_ok(), "{:?}", validate(&f));
}

#[test]
fn a_group_of_steps_writes_no_call_fields() {
    let written = to_markdown(&parse(WITH_FLOW_STEP).unwrap()).unwrap();
    let steps = written.split("```flow").nth(1).unwrap();
    assert!(
        !steps.contains("with:") && !steps.contains("calls:"),
        "{written}"
    );
}

#[test]
fn a_colon_in_the_name_or_description_is_read_as_words() {
    // What a model wrote for a real job: YAML alone reads the second colon as a mistake.
    let text = "---\nflowagent: 1\nname: Bakery: the site\ndescription: Builds a site in a folder: a \"home\" page and a menu\n---\n```flow\nnodes:\n  - { id: a, type: agent, prompt: \"hi\" }\n```\n";
    let flow = parse(text).unwrap();
    assert_eq!(flow.meta.name, "Bakery: the site");
    assert_eq!(
        flow.meta.description,
        "Builds a site in a folder: a \"home\" page and a menu"
    );
    // Anything else that is wrong is still said as it was.
    let broken = text.replace("flowagent: 1", "flowagent: [1");
    assert!(matches!(
        parse(&broken),
        Err(ParseError::Yaml {
            section: "front matter",
            ..
        })
    ));
}
