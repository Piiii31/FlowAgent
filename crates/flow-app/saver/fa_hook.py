"""FlowAgent's start for the TokenEconomizer hook.

Claude Code runs a hook inside the working folder, and Windows looks for a
program in the current folder before anywhere else, so a `claude.cmd` or
`powershell.exe` planted there could run. This leaves the folder before
anything else, and starts the saver's background work outside it too.
"""
import os
import sys


def main():
    state = os.environ.get("TOKENECONOMIZER_HOME")
    code = os.environ.get("TE_CORE_PATH")
    if not state or not code:
        sys.stdin.buffer.read()
        print("{}")
        return 0
    os.makedirs(state, exist_ok=True)
    os.chdir(state)
    # What it keeps comes from the sessions, which are private.
    os.umask(0o077)
    sys.path.insert(0, code)
    try:
        from tokeneconomizer.plugin import hook, winspawn

        spawn = winspawn.spawn
        winspawn.spawn = lambda cmd, cwd, env, log: spawn(cmd, state, env, log)
        return hook.main([])
    except Exception:  # a hook must never fail the agent
        import traceback

        with open(os.path.join(state, "errors.log"), "a", encoding="utf-8") as log:
            traceback.print_exc(file=log)
        print("{}")
        return 0


if __name__ == "__main__":
    sys.exit(main())
