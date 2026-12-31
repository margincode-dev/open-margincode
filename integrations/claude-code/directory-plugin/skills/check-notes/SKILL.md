---
name: check-notes
description: Check the notes in the project's MARGIN.md against the code and find the ones that no longer hold. Use when the user asks to check, review or clean up the margin notes, or after a large change or renaming in a project that has a MARGIN.md.
---

# Check the margin notes

`MARGIN.md` keeps a project's decisions and dead ends, under a heading for each file. A note that no
longer holds misleads the next reader, so this skill finds them. Change nothing before the user agrees.

1. Read `MARGIN.md`. If there is none, say so and stop.
2. For each heading, look whether the file still exists. If not, look for where it went: search for the
   functions its notes name, then for other words of the notes, such as a library or an address.
3. For each note, read the code it is about and decide:
   - **holds**: the code still does what the note says, or the dead end is still absent;
   - **moved**: it holds, but the file or the function has another name now;
   - **out of date**: the code does something else now;
   - **gone**: neither the file nor anything its note names is in the project any more;
   - **can't tell**: the code does not show it. This is common for reasons and dead ends, and not a fault.
4. Tell the user the result: how many notes hold, and one line for each of the others with what you saw
   in the code and what you propose (a new heading, a new text or removal; for "gone", removal, or a move
   to "Whole project" if the reason still matters). The code shows what changed, not why: ask the user for
   the new reason and never make one up. Leave "can't tell" notes as they are.
5. Make the changes the user agrees to, in `MARGIN.md` only.

With more than about 40 notes, ask which folder to start with.
