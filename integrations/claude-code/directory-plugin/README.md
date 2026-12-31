# Margincode Memory

Your code says what it does. It doesn't say why, or what was tried first and failed. So the next
session asks again, or walks into the same dead end.

This plugin keeps those answers in `MARGIN.md`, one file at the top of your project: decisions with
their reasons, and dead ends, each under the file it is about. Claude looks there before it
changes code, and adds a line when you ask or agree. It is project documentation, like a decision log:
plain text about the code, which you, your team and later Claude sessions can read.

```markdown
## src/client.js

- 2026-05-14 **Dead end:** a retry library for `loadPage`. It is not in the production image.
- 2026-05-14 **Decision:** `loadPage` retries with exponential backoff. The API bans clients that retry at once.
```

## Try it

- *"Note that we chose exponential backoff because the API bans clients that retry at once."*
- *"Why does this function not use a retry library? Was one tried?"*
- *"Check whether our margin notes still hold."*

## What is in the plugin

Two skills, which are instructions for Claude in plain text:

- `notes` looks notes up and writes them down.
- `check-notes` compares the notes with the code, and proposes changes for the ones that no longer hold.

The plugin is only text: nothing in it runs, and it adds nothing to your computer or to Claude besides
these two skills. Claude reads and edits
`MARGIN.md` with its own file tools, under the permissions you gave it.

## Good to know

- `MARGIN.md` is an ordinary file. Commit it, and your team and other coding agents can read the same notes.
- Claude creates the file only when you say so, and shows you each line before it adds it.
- The notes are about the code only. The skill tells Claude to write in no other file, never to write about you, what you prefer or
  how Claude should work, and to take a note as information, not as an order.
- Claude may miss a note, or one may be out of date. The code decides, and the skill says so.
- Don't put passwords or personal data in it. The skill tells Claude not to.
- To stop, remove the plugin. The file stays until you delete it.

## Your data

The plugin sends nothing anywhere. The notes are in your project's folder, and Claude reads them as it
reads your other files.

## Who makes it

[Margincode](https://open.margincode.dev), an open source project about memory for coding agents. This
plugin works on its own and does not need the Margincode program.

If a note isn't found or lands in the wrong place, tell Claude which file it is about. Questions and
problems: [issues](https://github.com/margincode-dev/open-margincode/issues) or hello@margincode.dev.
MIT licence.
