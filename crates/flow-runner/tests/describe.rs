use std::fs;

use flow_core::parse;
use flow_runner::describe;

fn flow(front: &str, graph: &str) -> flow_core::Flow {
    parse(&format!(
        "---\nflowagent: 1\nname: t\n{front}\n---\n```flow\n{graph}\n```\n"
    ))
    .unwrap()
}

#[test]
fn nodes_are_listed_with_their_models_and_loop_bodies() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, prompt: x, model: haiku},{id: d, type: debate, prompt: t, participants: [{model: sonnet}, {}]},{id: l, type: loop, max_iterations: 2, until: u, body: {nodes: [{id: y, type: agent, prompt: x}]}},{id: g, type: checkpoint}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    let lines: Vec<(usize, &str, &str)> = info
        .nodes
        .iter()
        .map(|n| (n.depth, n.id.as_str(), n.detail.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (0, "a", "agent, haiku"),
            (0, "d", "debate: sonnet, default model"),
            (0, "l", "loop, up to 2 times"),
            (1, "y", "agent, default model"),
            (0, "g", "checkpoint"),
        ]
    );
    assert_eq!(info.checkpoints, ["g"]);
}

#[test]
fn skills_say_whether_they_are_here_and_where_to_get_them() {
    let work = tempfile::tempdir().unwrap();
    let here = work.path().join(".claude/skills/here");
    fs::create_dir_all(&here).unwrap();
    fs::write(here.join("SKILL.md"), "x").unwrap();
    let f = flow(
        "requires: {skills: [{repo: o/r, path: skills/absent-zz, ref: abc}]}",
        "nodes: [{id: a, type: agent, prompt: x, skills: [here, absent-zz]},{id: b, type: agent, prompt: x, skills: [here]}]",
    );
    let info = describe(&f, work.path());
    let skills: Vec<(&str, bool, Option<&str>)> = info
        .skills
        .iter()
        .map(|s| {
            (
                s.name.as_str(),
                s.installed,
                s.source.as_ref().map(|r| r.repo.as_str()),
            )
        })
        .collect();
    assert_eq!(
        skills,
        [("absent-zz", false, Some("o/r")), ("here", true, None)]
    );
}

#[test]
fn mcp_settings_and_the_variables_they_read_are_spelled_out() {
    let f = flow(
        "permissions: [Read]\nbudget_usd: 1.5\nrequires: {mcp: [{name: web, config: {url: 'https://x.test/?k=${KEY}', headers: {A: '${TOKEN:-d}'}}}]}\ninputs: {q: {type: url, label: Link, required: true}}",
        "nodes: [{id: a, type: agent, prompt: x, mcp: [web]}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    assert_eq!(info.env_vars, ["KEY", "TOKEN"]);
    assert_eq!(info.mcp[0].name, "web");
    assert!(info.mcp[0].config.contains("https://x.test/"));
    assert_eq!(info.permissions, ["Read"]);
    assert_eq!(info.budget_usd, Some(1.5));
    let input = &info.inputs[0];
    assert_eq!(
        (input.name.as_str(), input.label.as_str(), input.required),
        ("q", "Link", true)
    );
}

#[test]
fn steps_that_can_do_more_than_the_permissions_are_called_out() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, prompt: x, mode: auto},{id: b, type: agent, prompt: x, browser: true},{id: p, type: agent, prompt: x, mode: plan}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    assert_eq!(info.auto, ["a"]);
    assert_eq!(info.browser, ["b"]);
    assert_eq!(info.checkpoints, ["p"]);
    let details: Vec<&str> = info.nodes.iter().map(|n| n.detail.as_str()).collect();
    assert_eq!(
        details,
        [
            "agent, default model, auto mode",
            "agent, default model, uses your browser",
            "agent, default model, plans first",
        ]
    );
}

#[test]
fn a_flow_step_lists_its_steps_one_level_in() {
    let f = flow(
        "",
        "nodes: [{id: g, type: flow, body: {nodes: [{id: y, type: agent, prompt: x, model: haiku}, {id: c, type: checkpoint}]}}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    let lines: Vec<(usize, &str, &str)> = info
        .nodes
        .iter()
        .map(|n| (n.depth, n.id.as_str(), n.detail.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (0, "g", "a flow of 2 steps"),
            (1, "y", "agent, haiku"),
            (1, "c", "checkpoint"),
        ]
    );
    assert_eq!(info.checkpoints, ["c"]);
}

#[test]
fn a_step_that_may_start_helpers_says_so() {
    let f = flow(
        "",
        "nodes: [{id: a, type: agent, helpers: true, prompt: x},{id: b, type: agent, prompt: y}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    assert_eq!(
        info.nodes[0].detail,
        "agent, default model, may use helper agents"
    );
    assert_eq!(info.nodes[1].detail, "agent, default model");
}

#[test]
fn a_tool_is_spelled_out_with_the_code_it_would_install_and_start() {
    let f = flow(
        "requires: {tools: [{name: leads, repo: o/r, ref: 0123456789abcdef0123456789abcdef01234567, about: Finds shops, setup: ['pip install -r requirements.txt', 'make'], run: python main.py, env: [LEADS_KEY]}]}",
        "nodes: [{id: a, type: agent, prompt: x, tools: [leads]},{id: b, type: agent, prompt: y}]",
    );
    let info = describe(&f, std::path::Path::new("."));
    let tool = &info.tools[0];
    assert_eq!(tool.name, "leads");
    assert_eq!(tool.repo, "o/r");
    assert_eq!(tool.about, "Finds shops");
    assert_eq!(tool.run, "python main.py");
    assert_eq!(tool.env, ["LEADS_KEY"]);
    assert_eq!(tool.used_by, ["a"]);
    // Each setup line is told apart by how ordinary it is.
    assert_eq!(tool.setup[0].line, "pip install -r requirements.txt");
    assert_eq!(tool.setup[0].judged, "usual");
    assert_eq!(tool.setup[1].judged, "unusual");
    assert!(tool.setup[1].why.contains("usual"), "{}", tool.setup[1].why);
}
