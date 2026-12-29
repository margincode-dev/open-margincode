#!/usr/bin/env bash
# Claude Code SessionEnd hook: tells av that the session ended, so that the next one in this folder
# is not told that another agent is changing the files it edited. Never fails the session's end.
command -v av >/dev/null 2>&1 || exit 0
av hook session-end
exit 0
