#!/usr/bin/env bash
# Claude Code SessionStart hook: prints a small Margincode context pack for the task of the session's
# directory (stdout is added to the session). Silent outside a task; never fails the session.
# `--outside-hook`: install.sh also installs outside.sh, so this session's quiet records may say
# nothing outside was read.
command -v av >/dev/null 2>&1 || exit 0
av hook session-start --outside-hook
exit 0
