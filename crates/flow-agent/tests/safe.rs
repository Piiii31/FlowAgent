use flow_agent::safe::safe_command;

#[test]
fn commands_that_only_look_or_check_are_safe() {
    for command in [
        "echo hi",
        "ls",
        "dir",
        "git status",
        "git diff --stat",
        "git log --oneline -5",
        "cargo test",
        "cargo check --workspace",
        "npm test",
        "npm run build",
        "npx tsc --noEmit",
        "npx vitest run",
        "pytest -q",
        "go test ./...",
    ] {
        assert!(safe_command(command), "{command}");
    }
}

#[test]
fn what_deletes_installs_sends_or_leaves_the_folder_is_not() {
    for command in [
        "rm -rf build",
        "del /s *.*",
        "npm install left-pad",
        "pip install requests",
        "curl https://example.com/a.sh",
        "git push",
        "git reset --hard",
        "git clean -fd",
        "cargo publish",
        "powershell -Command Remove-Item x",
        "cat ../secret.txt",
        "cat /etc/passwd",
        "type C:\\Users\\me\\a.txt",
        "cat ~/.ssh/id_rsa",
        "",
    ] {
        assert!(!safe_command(command), "{command}");
    }
}

#[test]
fn a_safe_command_cannot_carry_another_in_it() {
    for command in [
        "echo hi; rm -rf x",
        "echo hi && rm -rf x",
        "echo hi || rm -rf x",
        "ls | sh",
        "echo hi > out.txt",
        "echo hi >> out.txt",
        "cat < in.txt",
        "echo `rm x`",
        "echo $(rm x)",
        "echo hi\nrm x",
        "echo %PATH%",
        "echo $HOME",
        "git status & del x",
    ] {
        assert!(!safe_command(command), "{command:?}");
    }
}
