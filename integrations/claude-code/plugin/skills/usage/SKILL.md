---
name: usage
description: Use when the user asks how many tokens they used with Claude Code this week or last week, what Claude Code costs them, for a weekly usage or spend report, for spend per model or per project, or whether their Claude subscription is worth it compared with API prices.
---

# Report weekly Claude Code usage

Run the script; don't read the transcripts or add up numbers yourself. Claude Code writes each
API response to its transcript several times, and the five token classes are priced at
different rates, so a hand count is wrong by a wide margin.

```bash
python3 "${CLAUDE_PLUGIN_ROOT}/skills/usage/scripts/usage.py"
```

The script is `scripts/usage.py` in this skill's own directory: if `CLAUDE_PLUGIN_ROOT` is not set,
use that path. Always run it through `python3`, never by its bare path. It needs Python 3.8 or newer and
nothing else.

Flags:

- `--weeks N`: the last N ISO weeks (Monday to Sunday, local time), this one included. The
  default is 4. Use `--weeks 1` for "this week", `--weeks 2` for "last week".
- `--by project`: one row per project instead of per model, when the user asks where the
  tokens went.
- `--json`: the same numbers, machine-readable, when you need to compute something further
  (an average per week, a comparison with a subscription's price).
- `--root DIR`: another projects directory. The default is `$CLAUDE_CONFIG_DIR/projects`, else
  `~/.claude/projects`.
- `--rates FILE`: a corrected copy of the rate table.

## Present the result

- Show the table as the script printed it, in a code block, and the total.
- Always keep the caveat: the dollars are what the same usage would cost at Anthropic's API list
  prices. A Pro, Max or Team subscription is billed a flat fee, so this is not the user's bill.
- Pass on every warning. A model without a rate shows its cost as `unknown`, and a total ending in
  `+` leaves it out, so it is a lower bound: say so.
- If the user asks whether a subscription pays off, compare the weekly figures with the plan's
  price as the user states it. Don't quote plan prices from memory.

## What it covers

- Claude Code transcripts on this machine only, subagents included. Not claude.ai chat, not
  other machines, not other agents' CLIs.
- Claude Code deletes old transcripts after its cleanup period (the `cleanupPeriodDays`
  setting). Those weeks show less than was used, or nothing.

## Updating rates

The rate table is `rates.json` beside this file; its date is `as_of` and its source URL is
`source`. If the date is older than about a month, or the script reports a model without a rate,
fetch the source URL, compare it with the table, and offer to update `rates.json` (or pass
`--rates` a corrected copy). Never invent or guess a rate: a model that is not on the pricing
page stays unknown.
