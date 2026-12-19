use flow_core::*;

fn flow(front: &str, graph: &str) -> Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: {front}\n---\n```flow\n{graph}\n```\n"
    ))
    .unwrap()
}

/// A flow made on its own, that asks for `subject` and writes about it.
fn research() -> Flow {
    parse(
        "---\nflowagent: 1\nname: Research\ndescription: Studies a subject\ninputs:\n  subject: { type: text, required: true }\npermissions: [web]\n---\n```flow\nnodes:\n  - { id: look, type: agent, prompt: 'look up {{inputs.subject}}' }\n  - { id: write, type: agent, prompt: 'write up {{look.output}}' }\n  - { id: shown, type: output, from: '{{write.output}}' }\nedges: [look -> write, write -> shown]\n```\n",
    )
    .unwrap()
}

const CALLER: &str = "nodes:\n  - { id: pick, type: agent, prompt: pick a subject }\n  - id: r\n    type: flow\n    calls: Research\n    with: { subject: '{{pick.output}}' }\n    body: { nodes: [] }\nedges: [pick -> r]";

fn body_of<'a>(flow: &'a Flow, id: &str) -> &'a FlowStep {
    flow.graph
        .nodes
        .iter()
        .find_map(|n| match &n.kind {
            NodeKind::Flow(step) if n.id == id => Some(step),
            _ => None,
        })
        .unwrap()
}

fn found(name: &str) -> Result<Flow, String> {
    if name == "Research" {
        Ok(research())
    } else {
        Err("no saved flow has that name".into())
    }
}

#[test]
fn a_call_gets_a_copy_of_the_flow_it_names() {
    let mut f = flow("Swarm", CALLER);
    expand(&mut f, found).unwrap();
    let step = body_of(&f, "r");
    let ids: Vec<&str> = step.body.nodes.iter().map(|n| n.id.as_str()).collect();
    assert_eq!(ids, ["r_look", "r_write", "r_shown"]);
    assert_eq!(step.description, "Studies a subject");
    // The lines and what steps read of one another follow the new names.
    assert_eq!(step.body.edges[0].from, "r_look");
    let NodeKind::Agent(write) = &step.body.nodes[1].kind else {
        panic!()
    };
    assert_eq!(write.prompt, "write up {{r_look.output}}");
    // The inputs it asks for are left to what it is given.
    let NodeKind::Agent(look) = &step.body.nodes[0].kind else {
        panic!()
    };
    assert_eq!(look.prompt, "look up {{inputs.subject}}");
    assert!(validate(&f).is_ok(), "{:?}", validate(&f));
    // And the copy stands alone: written and read back it is the same.
    assert_eq!(parse(&to_markdown(&f).unwrap()).unwrap(), f);
}

#[test]
fn two_calls_of_one_flow_keep_their_own_steps() {
    let graph = format!("{CALLER}\n  - id: r2\n    type: flow\n    calls: Research\n    with: {{ subject: x }}\n    body: {{ nodes: [] }}");
    let graph = graph.replace("edges: [pick -> r]\n  - id: r2", "  - id: r2");
    let mut f = flow("Swarm", &format!("{graph}\nedges: [pick -> r]"));
    expand(&mut f, found).unwrap();
    assert!(validate(&f).is_ok(), "{:?}", validate(&f));
    assert_eq!(body_of(&f, "r2").body.nodes[0].id, "r2_look");
}

#[test]
fn what_the_flow_needs_joins_the_flow_that_calls_it() {
    let mut f = flow("Swarm", CALLER);
    expand(&mut f, found).unwrap();
    assert_eq!(f.meta.permissions, ["web"]);
}

#[test]
fn an_input_that_is_not_given_is_said_not_guessed() {
    let mut f = flow(
        "Swarm",
        &CALLER.replace("with: { subject: '{{pick.output}}' }", "with: {}"),
    );
    let e = expand(&mut f, found).unwrap_err();
    assert!(e.contains("needs the input `subject`"), "{e}");
}

#[test]
fn an_input_the_flow_does_not_have_is_said_with_the_ones_it_has() {
    let mut f = flow(
        "Swarm",
        &CALLER.replace("with: { subject:", "with: { topic:"),
    );
    let e = expand(&mut f, found).unwrap_err();
    assert!(
        e.contains("no input `topic`") && e.contains("subject"),
        "{e}"
    );
}

#[test]
fn a_flow_that_cannot_be_found_is_named() {
    let mut f = flow(
        "Swarm",
        &CALLER.replace("calls: Research", "calls: Nothing"),
    );
    let e = expand(&mut f, found).unwrap_err();
    assert!(
        e.contains("calls `Nothing`") && e.contains("no saved flow"),
        "{e}"
    );
}

#[test]
fn a_default_fills_an_input_that_is_not_given() {
    let mut called = research();
    let spec = called.meta.inputs.get_mut("subject").unwrap();
    spec.required = false;
    spec.default = Some("bees".into());
    let mut f = flow(
        "Swarm",
        &CALLER.replace("with: { subject: '{{pick.output}}' }", "with: {}"),
    );
    expand(&mut f, |_| Ok(called.clone())).unwrap();
    assert_eq!(
        body_of(&f, "r")
            .with
            .as_ref()
            .unwrap()
            .get("subject")
            .map(String::as_str),
        Some("bees")
    );
}

#[test]
fn a_connector_with_another_setup_is_kept_beside_the_one_the_flow_has() {
    let with_server = |config: &str| {
        parse(&format!(
            "---\nflowagent: 1\nname: Research\ninputs:\n  subject: {{ type: text }}\nrequires:\n  mcp:\n    - {{ name: web, config: {config} }}\n---\n```flow\nnodes:\n  - {{ id: look, type: agent, mcp: [web], prompt: 'look up {{{{inputs.subject}}}}' }}\n```\n"
        ))
        .unwrap()
    };
    let mut f = parse(&format!(
        "---\nflowagent: 1\nname: Swarm\nrequires:\n  mcp:\n    - {{ name: web, config: {{command: one}} }}\n---\n```flow\n{CALLER}\n```\n"
    ))
    .unwrap();
    expand(&mut f, |_| Ok(with_server("{command: two}"))).unwrap();
    let names: Vec<&str> = f
        .meta
        .requires
        .mcp
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, ["web", "r_web"]);
    let NodeKind::Agent(look) = &body_of(&f, "r").body.nodes[0].kind else {
        panic!()
    };
    assert_eq!(look.mcp, ["r_web"]);
    assert!(validate(&f).is_ok(), "{:?}", validate(&f));
}
