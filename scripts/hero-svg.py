#!/usr/bin/env python3
"""Draws the README's top animation, docs/img/hero.svg, from site/memory-replay.json.

    scripts/memory-replay.py && scripts/hero-svg.py

Every line on the picture is taken from that recording of the real `av`; a line that is no longer
there stops the script. The loop opens on the finished picture, so a reader who scrolls past still sees
the point; one who asked for reduced motion sees only that. Standard library only.
"""
import json
import pathlib
import re
import sys
import textwrap
from html import escape

ROOT = pathlib.Path(__file__).resolve().parent.parent
STEPS = json.loads((ROOT / "site/memory-replay.json").read_text())["steps"]
WIDTH, LEFT, CHAR, LINE, LOOP, OPEN = 860, 28, 8.1, 21, 20.0, 13.6  # px, px, px a character, px a line, s, s
TEXT, DIM, CORAL, GREEN, BLUE = "#e9e7e1", "#8b8e99", "#ff7a5c", "#7fd1a0", "#8fb0ff"

body: list[str] = []
style: list[str] = []
y = 58


def step(actor: str, start: str) -> dict:
    for s in STEPS:
        if s["actor"] == actor and start in s["cli"]:
            return s
    sys.exit(f"no step of {actor} with {start!r} in the recording")


def line(out: str, pattern: str) -> str:
    found = re.search(pattern, out, re.M)
    return found.group(0) if found else sys.exit(f"not in the recording: {pattern}")


def appear(at: float) -> str:
    """A class that shows its element from second `at` to the end of the loop."""
    name, on = f"a{len(style)}", at / LOOP * 100
    style.append(f"@keyframes {name}{{0%,{on:.2f}%{{opacity:0}}{on + 1:.2f}%,98%{{opacity:1}}100%{{opacity:0}}}}"
                 f".{name}{{animation:{name} {LOOP}s linear -{OPEN}s infinite}}")
    return name


def text(at: float, words: str, colour: str = TEXT, indent: int = 0, bold: bool = False) -> None:
    global y
    weight = ' font-weight="600"' if bold else ""
    body.append(f'<text class="{appear(at)}" x="{LEFT + indent * CHAR:.1f}" y="{y}" fill="{colour}"{weight} '
                f'textLength="{len(words) * CHAR:.1f}">{escape(words)}</text>')
    y += LINE


def typed(at: float, seconds: float, words: str, prompt: str = "$") -> None:
    """A command, typed: a cover in the background's colour moves off it one character at a time."""
    global y
    long, name = (len(words) + 2) * CHAR, f"t{len(style)}"
    on, off = at / LOOP * 100, (at + seconds) / LOOP * 100
    style.append(f"@keyframes {name}{{0%,{on:.2f}%{{transform:none;animation-timing-function:steps({len(words)})}}"
                 f"{off:.2f}%,100%{{transform:translateX({long:.0f}px)}}}}"
                 f".{name}{{animation:{name} {LOOP}s -{OPEN}s infinite}}")
    body.append(f'<g class="{appear(at)}"><text x="{LEFT}" y="{y}" fill="{GREEN}">{prompt}</text>'
                f'<text x="{LEFT + 2 * CHAR:.1f}" y="{y}" fill="{TEXT}" textLength="{len(words) * CHAR:.1f}">'
                f'{escape(words)}</text>'
                f'<rect class="cover {name}" x="{LEFT + 2 * CHAR:.1f}" y="{y - 15}" width="{long:.0f}" height="20"/></g>')
    y += LINE


def scene(at: float, who: str, when: str, colour: str) -> None:
    global y
    y += 14
    chip = len(who) * 7.6 + 22
    body.append(f'<g class="{appear(at)}"><rect x="{LEFT}" y="{y - 16}" width="{chip:.0f}" height="23" rx="11.5" '
                f'fill="{colour}" fill-opacity=".16"/><text class="sans" x="{LEFT + 11}" y="{y}" fill="{colour}" '
                f'font-weight="600">{who}</text><text class="sans" x="{LEFT + chip + 10:.0f}" y="{y}" '
                f'fill="{DIM}">{when}</text></g>')
    y += LINE + 6


init = step("human", "av init")
scene(0.2, "You", "once, in your repository", GREEN)
typed(0.6, 1.4, init["cli"].removeprefix("cd shop && "))
text(2.4, line(init["out"], r"^Memory: .*$"), DIM)

scene(4.2, "Claude Code", "finds out what does not work, and leaves two notes", CORAL)
for at, kind in ((4.8, "attempt"), (7.4, "decision")):
    note = step("claude", f"--kind {kind}")
    command, summary = note["cli"].removeprefix("AV_AGENT=claude ").split(" --summary ")
    typed(at, 0.8, f"{command} \\")
    typed(at + 0.8, 0.8, f"  --summary {summary}", prompt=" ")
    text(at + 1.8, line(note["out"], r"^recorded rec:\w+ \(\w+\)$"), DIM)

pack = step("codex", "session-start")["out"]
scene(10.4, "Codex", "the next session starts with this, before it reads a file", BLUE)
text(11.0, line(pack, r"^## Decisions & dead ends$"), TEXT, bold=True)
for at, kind, colour in ((11.6, "decision", GREEN), (12.4, "attempt", CORAL)):
    head, anchors = line(pack, rf"^- rec:\w+ {kind}: .*\n  anchors: .*$").split("\n")
    for n, part in enumerate(textwrap.wrap(head, 94)):
        text(at, part, colour, indent=2 if n else 0)
    text(at, anchors.strip(), DIM, indent=2)
text(13.2, line(pack, r"^tokens: \d+/\d+$"), DIM)

height = y + 6
longest = max(len(t) for t in re.findall(r'textLength="[\d.]+">([^<]*)<', "".join(body)))
if LEFT * 2 + (longest + 2) * CHAR > WIDTH:
    sys.exit(f"a line of {longest} characters does not fit in {WIDTH} px")
svg = f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {height}" width="{WIDTH}" height="{height}" role="img" aria-labelledby="t">
<title id="t">Claude Code records a dead end and a decision; Codex's next session starts with both</title>
<style>
text{{font:13.5px ui-monospace,SFMono-Regular,Menlo,Consolas,"Liberation Mono",monospace;white-space:pre}}
.sans{{font:13.5px -apple-system,"Segoe UI",Inter,Helvetica,Arial,sans-serif}}
.cover{{fill:#0f1116;transform:translateX({WIDTH}px)}}
@media (prefers-reduced-motion:no-preference){{
{chr(10).join(style)}
}}
</style>
<clipPath id="w"><rect width="{WIDTH}" height="{height}" rx="12"/></clipPath>
<g clip-path="url(#w)">
<rect width="{WIDTH}" height="{height}" fill="#0f1116"/>
<rect width="{WIDTH}" height="34" fill="#181b22"/>
<circle cx="22" cy="17" r="5.5" fill="#ff5f57"/><circle cx="41" cy="17" r="5.5" fill="#febc2e"/><circle cx="60" cy="17" r="5.5" fill="#28c840"/>
<text x="{WIDTH / 2}" y="22" fill="{DIM}" text-anchor="middle">~/shop</text>
{chr(10).join(body)}
</g>
</svg>
"""
(ROOT / "docs/img/hero.svg").write_text(svg)
print(f"wrote docs/img/hero.svg ({len(svg) // 1024} KB, {height} px high)")
