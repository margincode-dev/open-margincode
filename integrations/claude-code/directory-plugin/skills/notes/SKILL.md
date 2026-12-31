---
name: notes
description: Look up or record what coding agents learned about this code, with Margincode's `av` program. Use when the user asks why code is the way it is, what was tried before or what earlier sessions decided, or asks to remember or write down a decision or a dead end about the code.
---

# Notes about the code

The notes are kept by `av`, in the memory of the current repository. If `av` is not installed or
the repository is not connected, say so and offer the `setup` skill of this plugin.

If this session has the `av` MCP tools, use those; the commands below do the same.

## Look up

```bash
av search retry                 # notes with these words
av why src/client.py            # the notes about a file
av why src/client.py:42         # and the commit that last changed the line
av expand rec:0253d01b          # the full text of a note, by the id the others print
```

Tell the user which note an answer comes from. A note is what an agent or a person wrote at the time:
where the code says otherwise, say so and trust the code.

## Record

Record when the user asks to, or when they agree to your offer. One note for one fact:

```bash
av record --kind decision --summary "Retry with exponential backoff: the API bans clients that retry at once" --anchor src/client.py:fetch
av record --kind attempt --summary "tenacity: not installed in the production image" --anchor src/client.py
```

- `decision` is a choice and its reason. `attempt` is something that did not work, and why. `note` is
  any other fact about the code.
- The summary has at most 200 characters; `--body` holds the rest.
- `--anchor` names the file, or the file and the function, that the note is about.
- To correct a note, record the right one with `--supersedes` and the old note's id.
- Never put a password, a key or personal data in a note: other agents read them.
