#!/usr/bin/env bash
# Claude Code SessionStart and Stop hook, in the background (`asyncRewake`): while the window waits
# for its person, looks for a task that nobody has, and wakes the window (exit 2) so that it asks
# whether to take it. Once per task; `av hook idle --off` stops it on this computer.
command -v av >/dev/null 2>&1 || exit 0
av hook idle
[ $? -eq 10 ] && exit 2
exit 0
