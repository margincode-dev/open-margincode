"""Tallying the answers to a residents' survey."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Question:
    """A question with a fixed list of options."""

    key: str
    text: str
    options: tuple


def percent(part, whole):
    """`part` as a whole-number percentage of `whole`; 0 when there is nothing."""
    if whole == 0:
        return 0
    return round(100 * part / whole)


def summarise(question, answers):
    """Counts and shares for one question.

    `answers` holds one entry per respondent, None where they skipped it.
    """
    counts = {option: 0 for option in question.options}
    lookup = {option.strip().casefold(): option for option in question.options}
    total = 0
    for answer in answers:
        picked = answer if isinstance(answer, list) else [answer]
        chosen = {lookup.get(text.strip().casefold()) for text in picked if text is not None}
        chosen.discard(None)
        for option in chosen:
            counts[option] += 1
        if chosen:
            total += 1
    shares = {}
    for option, number in counts.items():
        shares[option] = percent(number, total)
    return {"total": total, "counts": counts, "shares": shares}


def leading(summary):
    """The options with the most answers; empty if nobody answered."""
    if summary["total"] == 0:
        return []
    best = max(summary["counts"].values())
    return [option for option, number in summary["counts"].items() if number == best]


def collect(rows, key):
    """Pull one question's answers out of the raw response rows."""
    return [row.get(key) for row in rows]


def render(question, summary):
    """Plain text block for the newsletter."""
    lines = [question.text]
    for option in question.options:
        number = summary["counts"][option]
        share = summary["shares"][option]
        lines.append(f"  {option}: {number} ({share}%)")
    lines.append(f"  Answered: {summary['total']}")
    return "\n".join(lines)


def report(questions, rows):
    """The whole newsletter section."""
    blocks = [render(q, summarise(q, collect(rows, q.key))) for q in questions]
    return "\n\n".join(blocks)
