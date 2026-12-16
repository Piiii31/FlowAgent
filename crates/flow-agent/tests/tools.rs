use flow_agent::permit::Rules;
use flow_agent::tools::{clip, definitions, run, strip_html};
use flow_core::StepMode;
use serde_json::json;

fn auto(dir: &std::path::Path) -> Rules {
    Rules::new(&[], StepMode::Auto, false, dir, &[])
}

#[tokio::test]
async fn write_then_read_gives_numbered_lines() {
    let dir = tempfile::tempdir().unwrap();
    let rules = auto(dir.path());
    let said = run(
        &rules,
        "Write",
        &json!({"file_path": "a/b.txt", "content": "one\ntwo\nthree\n"}),
    )
    .await;
    assert!(said.starts_with("Wrote 14 bytes"), "{said}");
    let read = run(&rules, "Read", &json!({"file_path": "a/b.txt"})).await;
    assert_eq!(read, "1\tone\n2\ttwo\n3\tthree");
    let part = run(
        &rules,
        "Read",
        &json!({"file_path": "a/b.txt", "offset": 2, "limit": 1}),
    )
    .await;
    assert_eq!(part, "2\ttwo");
}

#[tokio::test]
async fn edit_needs_one_clear_match() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f.txt"), "a b a").unwrap();
    let rules = auto(dir.path());
    let twice = run(
        &rules,
        "Edit",
        &json!({"file_path": "f.txt", "old_string": "a", "new_string": "x"}),
    )
    .await;
    assert!(twice.contains("2 times"), "{twice}");
    let none = run(
        &rules,
        "Edit",
        &json!({"file_path": "f.txt", "old_string": "zzz", "new_string": "x"}),
    )
    .await;
    assert!(none.contains("not in the file"), "{none}");
    let ok = run(
        &rules,
        "Edit",
        &json!({"file_path": "f.txt", "old_string": "b", "new_string": "x"}),
    )
    .await;
    assert!(ok.starts_with("Changed"), "{ok}");
    let all = run(
        &rules,
        "Edit",
        &json!({"file_path": "f.txt", "old_string": "a", "new_string": "y", "replace_all": true}),
    )
    .await;
    assert!(all.contains("2 places"), "{all}");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("f.txt")).unwrap(),
        "y x y"
    );
}

#[tokio::test]
async fn glob_and_grep_find_things_and_skip_git() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(root.join("src/a.rs"), "fn main() {}\nlet needle = 1;\n").unwrap();
    std::fs::write(root.join("src/b.md"), "needle in docs").unwrap();
    std::fs::write(root.join(".git/c.rs"), "needle hidden").unwrap();
    std::fs::write(root.join("top.rs"), "x").unwrap();
    let rules = auto(root);
    assert_eq!(
        run(&rules, "Glob", &json!({"pattern": "**/*.rs"})).await,
        "src/a.rs\ntop.rs"
    );
    // One star does not cross folders.
    assert_eq!(
        run(&rules, "Glob", &json!({"pattern": "*.rs"})).await,
        "top.rs"
    );
    assert_eq!(
        run(&rules, "Glob", &json!({"pattern": "*.zip"})).await,
        "No files match."
    );
    let all = run(&rules, "Grep", &json!({"pattern": "needle"})).await;
    assert_eq!(all, "src/a.rs:2:let needle = 1;\nsrc/b.md:1:needle in docs");
    let only = run(
        &rules,
        "Grep",
        &json!({"pattern": "NEEDLE", "glob": "*.md", "ignore_case": true}),
    )
    .await;
    assert_eq!(only, "src/b.md:1:needle in docs");
    assert!(run(&rules, "Grep", &json!({"pattern": "("}))
        .await
        .starts_with("Error: not a regular expression"));
}

#[tokio::test]
async fn bash_answers_with_what_the_command_printed_and_its_failure() {
    let dir = tempfile::tempdir().unwrap();
    let rules = auto(dir.path());
    let said = run(&rules, "Bash", &json!({"command": "echo hello"})).await;
    assert_eq!(said, "hello");
    let failed = run(
        &rules,
        "Bash",
        &json!({"command": "echo oops 1>&2; exit 3"}),
    )
    .await;
    assert!(
        failed.contains("oops") && failed.contains("[exit code 3]"),
        "{failed}"
    );
}

#[tokio::test]
async fn a_command_that_takes_too_long_is_stopped() {
    let dir = tempfile::tempdir().unwrap();
    let rules = auto(dir.path());
    let started = std::time::Instant::now();
    let said = run(
        &rules,
        "Bash",
        &json!({"command": "sleep 20", "timeout_ms": 300}),
    )
    .await;
    assert!(said.contains("took longer"), "{said}");
    assert!(started.elapsed().as_secs() < 10);
}

#[tokio::test]
async fn a_binary_file_and_a_missing_file_are_told_not_crashed_on() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("b.bin"), [0u8, 1, 2, 3]).unwrap();
    let rules = auto(dir.path());
    assert!(run(&rules, "Read", &json!({"file_path": "b.bin"}))
        .await
        .contains("not a text file"));
    assert!(run(&rules, "Read", &json!({"file_path": "none.txt"}))
        .await
        .starts_with("Error: cannot open"));
    assert!(run(&rules, "Read", &json!({}))
        .await
        .contains("`file_path` is needed"));
}

#[test]
fn only_the_tools_a_step_may_use_are_offered() {
    let dir = tempfile::tempdir().unwrap();
    let rules = Rules::new(
        &["Read".into(), "Bash(git *)".into()],
        StepMode::Safe,
        false,
        dir.path(),
        &[],
    );
    let names: Vec<String> = definitions(&rules)
        .iter()
        .map(|d| d["function"]["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["Read", "Bash"]);
    for tool in definitions(&auto(dir.path())) {
        assert_eq!(tool["type"], "function");
        assert!(tool["function"]["parameters"]["required"].is_array());
    }
}

#[test]
fn long_output_is_cut_and_html_loses_its_tags() {
    assert_eq!(clip("short", 10), "short");
    assert!(clip(&"x".repeat(50), 10).contains("[cut"));
    let page = "<html><head><style>p{}</style><script>alert(1)</script></head><body><h1>Hi &amp; bye</h1><p>text</p></body></html>";
    assert_eq!(strip_html(page), "Hi & bye\ntext");
}
