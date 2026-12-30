#!/usr/bin/env bash
# Claude Code UserPromptSubmit hook: outside a task, adds what is recorded about the message the
# person just sent (decisions, dead ends) beside it, each record once per session. Never blocks it,
# and says nothing when the daemon is on another machine.
command -v av >/dev/null 2>&1 || exit 0
av hook prompt
exit 0
