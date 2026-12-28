#!/usr/bin/env bash
# Claude Code PostToolUse and PostToolUseFailure hook (WebFetch, WebSearch, Bash, PowerShell, MCP
# tools): tells av the session read outside content, so its later records say so. Sends the
# session, the kind and an MCP tool's name only, never a URL, a query, arguments or content.
# Never fails the tool call.
command -v av >/dev/null 2>&1 || exit 0
av hook outside
exit 0
