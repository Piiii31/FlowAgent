//! A mission: one file holding a board of steps and the flows the steps call, each once.

use flow_core::{expand, parse, to_markdown, validate, Flow, NodeKind};

fn mission(front: &str, block: &str) -> Flow {
    let text = format!(
        "---\nflowagent: 1\nname: Tiny web OS\n{front}---\nThe goal.\n\n```flow\n{block}\n```\n"
    );
    parse(&text).unwrap()
}

const BOARD: &str = "flows:
  build_app:
    description: Builds one app
    inputs:
      app: { type: text, required: true }
    nodes:
      - { id: write, type: agent, prompt: \"Write the {{inputs.app}} carefully\" }
      - { id: check, type: agent, prompt: \"Check {{write.output}}\" }
    edges:
      - write -> check
nodes:
  - { id: files, type: flow, calls: build_app, with: { app: file manager } }
  - { id: term, type: flow, calls: build_app, with: { app: terminal } }
  - { id: paint, type: flow, calls: build_app, with: { app: paint } }";

fn none(name: &str) -> Result<Flow, String> {
    Err(format!("there is no flow {name}"))
}

fn body_ids(flow: &Flow, id: &str) -> Vec<String> {
    let node = flow.graph.nodes.iter().find(|n| n.id == id).unwrap();
    let NodeKind::Flow(step) = &node.kind else {
        panic!("not a call")
    };
    step.body.nodes.iter().map(|n| n.id.clone()).collect()
}

#[test]
fn a_worker_used_three_times_is_written_once() {
    let mut flow = mission("", BOARD);
    expand(&mut flow, none).unwrap();
    assert_eq!(body_ids(&flow, "term"), ["term_write", "term_check"]);
    validate(&flow).unwrap();

    let text = to_markdown(&flow).unwrap();
    assert_eq!(text.matches("carefully").count(), 1, "{text}");
    assert!(!text.contains("term_write"), "{text}");

    let mut again = parse(&text).unwrap();
    expand(&mut again, none).unwrap();
    assert_eq!(again, flow);
}

#[test]
fn the_files_own_flows_are_looked_in_before_any_other() {
    let block = format!("{BOARD}\n  - {{ id: other, type: flow, calls: elsewhere, with: {{}} }}");
    let mut flow = mission("", &block);
    let asked = std::cell::RefCell::new(Vec::new());
    expand(&mut flow, |name| {
        asked.borrow_mut().push(name.to_string());
        Ok(mission(
            "",
            "nodes:\n  - { id: z, type: agent, prompt: outside }",
        ))
    })
    .unwrap();
    assert_eq!(*asked.borrow(), ["elsewhere"]);
    assert_eq!(body_ids(&flow, "other"), ["other_z"]);
    // What came from outside travels in the file, since it has no other home.
    assert!(to_markdown(&flow).unwrap().contains("outside"));
}

#[test]
fn a_worker_may_call_a_worker() {
    let block = "flows:
  leaf:
    nodes:
      - { id: a, type: agent, prompt: leaf }
  branch:
    nodes:
      - { id: l, type: flow, calls: leaf, with: {} }
nodes:
  - { id: top, type: flow, calls: branch, with: {} }";
    let mut flow = mission("", block);
    expand(&mut flow, none).unwrap();
    validate(&flow).unwrap();
    let NodeKind::Flow(top) = &flow.graph.nodes[0].kind else {
        panic!("not a call")
    };
    let NodeKind::Flow(inner) = &top.body.nodes[0].kind else {
        panic!("not a call")
    };
    assert_eq!(inner.body.nodes[0].id, "top_l_a");
}

#[test]
fn a_flow_that_calls_itself_is_refused() {
    for block in [
        "flows:\n  a:\n    nodes:\n      - { id: x, type: flow, calls: a, with: {} }\nnodes:\n  - { id: s, type: flow, calls: a, with: {} }",
        "flows:\n  a:\n    nodes:\n      - { id: x, type: flow, calls: b, with: {} }\n  b:\n    nodes:\n      - { id: y, type: flow, calls: a, with: {} }\nnodes:\n  - { id: s, type: flow, calls: a, with: {} }",
    ] {
        let mut flow = mission("", block);
        let error = expand(&mut flow, none).unwrap_err();
        assert!(error.contains("calls itself"), "{error}");
    }
}

#[test]
fn a_broken_worker_nobody_calls_is_still_found() {
    let block = "flows:\n  spare:\n    nodes:\n      - { id: x, type: agent, prompt: \"{{missing.output}}\" }\nnodes:\n  - { id: s, type: agent, prompt: hi }";
    let flow = mission("", block);
    let errors = validate(&flow).unwrap_err();
    let said: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert!(said.iter().any(|e| e.contains("spare")), "{said:?}");
}

#[test]
fn notes_and_zones_stay_with_the_file() {
    let block = "nodes:
  - { id: a, type: agent, prompt: hi }
notes:
  - { text: \"Watch the build\", near: a }
  - { text: \"Moved by hand\", at: [40.0, -20.0], size: [200.0, 80.0], tone: lime }
zones:
  - { title: \"Kernel\", steps: [a], tone: amber }";
    let flow = mission("", block);
    assert_eq!(flow.notes.len(), 2);
    assert_eq!(flow.zones[0].title, "Kernel");
    let again = parse(&to_markdown(&flow).unwrap()).unwrap();
    assert_eq!(again, flow);
}

#[test]
fn an_ordinary_flow_is_written_without_any_of_it() {
    let flow = mission("", "nodes:\n  - { id: a, type: agent, prompt: hi }");
    let text = to_markdown(&flow).unwrap();
    for word in ["flows:", "notes:", "zones:"] {
        assert!(!text.contains(word), "{text}");
    }
}

#[test]
fn an_edited_copy_inside_a_call_is_not_thrown_away() {
    let mut flow = mission("", BOARD);
    expand(&mut flow, none).unwrap();
    let node = flow
        .graph
        .nodes
        .iter_mut()
        .find(|n| n.id == "term")
        .unwrap();
    let NodeKind::Flow(step) = &mut node.kind else {
        panic!("not a call")
    };
    let NodeKind::Agent(agent) = &mut step.body.nodes[0].kind else {
        panic!("not a step")
    };
    agent.prompt = "Write the terminal by hand".into();

    let text = to_markdown(&flow).unwrap();
    assert!(text.contains("by hand"), "{text}");
    // The other two are still written as the call alone.
    assert_eq!(text.matches("carefully").count(), 1, "{text}");
    let mut again = parse(&text).unwrap();
    expand(&mut again, none).unwrap();
    assert_eq!(again, flow);
}

#[test]
fn built_files_after_the_mark_are_not_part_of_the_flow() {
    let flow = "---\nflowagent: 1\nname: Shared\n---\n# Shared\n\n```flow\nnodes:\n  - { id: a, type: agent, prompt: hello }\n```\n";
    // What a brought file holds must never be read as the flow, or as words for a model.
    let text = format!(
        "{flow}\n{}\n\n### `a.md`\n\n````\n```flow\nnodes: []\n```\nsecret words\n````\n",
        flow_core::FILES_MARK
    );
    let read = flow_core::parse(&text).unwrap();
    assert_eq!(read.graph.nodes.len(), 1);
    assert_eq!(read.body, "# Shared");
    assert_eq!(flow_core::parse(&text.replace('\n', "\r\n")).unwrap(), read);
}
