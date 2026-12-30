#!/usr/bin/env bash
# Installs the Margincode hooks for Claude Code: copies them to ~/.claude/av-hooks and merges
# settings.snippet.json into ~/.claude/settings.json (the previous file is kept as settings.json.bak).
# Running it again replaces the Margincode hooks instead of adding them twice.
set -euo pipefail
if ! command -v jq >/dev/null 2>&1; then
    echo "install.sh: jq is required (https://jqlang.github.io/jq/)" >&2
    exit 1
fi
here=$(cd "$(dirname "$0")" && pwd)
claude="$HOME/.claude"
dest="$claude/av-hooks"
settings="$claude/settings.json"
# The Stop hook may wait this long for work (see `av hook stop`); Claude Code must allow it more.
wait="${AV_HOOK_WAIT_SECS:-600}"
case "$wait" in
    '' | *[!0-9]*) echo "install.sh: AV_HOOK_WAIT_SECS must be a whole number of seconds, got '$wait'; nothing changed" >&2; exit 1 ;;
esac
stop_timeout=$((wait + 60))
mkdir -p "$dest"
install -m 0755 "$here/hooks/session-start.sh" "$here/hooks/pre-read.sh" "$here/hooks/post-edit.sh" "$here/hooks/outside.sh" "$here/hooks/stop.sh" "$here/hooks/session-end.sh" "$here/hooks/idle.sh" "$dest/"
[ -f "$settings" ] || echo '{}' >"$settings"
jq empty "$settings" || { echo "install.sh: $settings is not valid JSON; nothing changed" >&2; exit 1; }
cp "$settings" "$settings.bak"
snippet=$(jq --arg dir "$dest" --argjson stop_timeout "$stop_timeout" \
    'walk(if type == "string" then sub("__AV_HOOKS__"; $dir) else . end)
     | (.hooks.Stop[].hooks[] | select(.command | endswith("/stop.sh"))).timeout = $stop_timeout' \
    "$here/settings.snippet.json")
jq --argjson add "$snippet" '
  def ours: (.command // "") | test("/av-hooks/");
  # a person may have added a command to an entry of ours
  def theirs: if (.hooks // []) | any(ours) then .hooks |= map(select(ours | not)) | select(.hooks != []) else . end;
  .hooks = (.hooks // {})
  | reduce ($add.hooks | to_entries[]) as $e (.;
      .hooks[$e.key] = (((.hooks[$e.key] // []) | map(theirs)) + $e.value))
' "$settings.bak" >"$settings.tmp"
mv "$settings.tmp" "$settings"
echo "Margincode hooks installed: $dest (settings: $settings, previous: $settings.bak)"
