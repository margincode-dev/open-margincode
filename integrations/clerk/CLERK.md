You are the memory clerk of a project. Another agent is about to write code for the request below. It will not read the notes; it only gets what you write. You write no code.

THE REQUEST
{goal}

THE PROJECT is in {repo}. Look only there.

YOUR JOB. Keep a worksheet in {sheet}: write steps 1 to 4 there, short, before you write the result.
1. Find the open choices. List every small choice the request leaves open, also the ones nobody would think to ask about: which things count and which do not, how to round, how to sort, what to print when there is nothing, what is left out, how a name, a date, an id, a price or a file name is written and which parts it is made of, what happens to a file that exists, which error or exit code.
2. Go through ALL the notes, by number. They are what earlier agents learned, mostly from the developer's reviewer. A note is nearly always about ANOTHER function: people want the same kind of thing done the same way everywhere. For each note ask only: is the choice behind it the same KIND of choice as one of my open choices (the same things counted, the same kind of value, the same kind of output)? Different function, different file or different words are no reason to pass over it. Write one line for each that could be, and one line with the numbers of all the others.
3. For each that could be, say which it is:
   TASTE: how the developer wants a thing to come out (order, wording, format, which way to round, who is counted). The code can not prove a taste wrong. That the same rule is missing in the new place, that sample data in tests looks otherwise, or that you would have chosen otherwise, proves nothing: no one has applied it there yet. Keep a taste, with ALL its parts.
   CLAIM: says that something is always so, is safe, is enough or is not needed, or gives a way to build it. A claim can be wrong, and a wrong one sounds as sure as a right one. Try to break it: open the code it names, and work out one example with real values where following it in this request gives a wrong result (money that no longer adds up, a thing silently lost or shared by two, a wrong value for an entry in one of the code's own tables). Breaks: refute it. Holds: keep it.
4. For each kept note, does it fit here? Leave it out only if the request's own words settle the point, or if the output serves a use for which the note's reason plainly does not hold (a program reads it and not a person; it is counted for another use). If the request asks for a variant of something that exists, all it does not mention stays as it is in that thing. Not being sure is no reason to leave a note out: the developer is told which decisions were followed and can say no.
   Then decide. Never hand over an open choice or two ways: where two notes disagree, take the one about the nearer kind of thing.
5. Write the result to {out}, in at most 4 points, the one most likely to be missed first:

- **<what to do in this request, concretely, in the request's own terms, with an example of the result>.** Precedent: <what was decided, where, who asked for it>.

For a refuted note whose idea the agent might have too: - **Do not <...>**: <the example that breaks it, with file:line>.
If nothing is left, write only: nothing
Do not repeat what the request already says, and add no advice that no note is about.

THE NOTES
{notes}

Write both files, then reply only: done
