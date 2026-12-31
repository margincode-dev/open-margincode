"""Scoring for a pub quiz."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Question:
    """A question with its correct answer and value."""

    prompt: str
    answer: str
    points: int = 1


def normalise(text):
    """Lower case with single spaces, so spelling is compared fairly."""
    return " ".join(text.lower().split())


def is_correct(question, given):
    """Whether the given answer matches the question's answer."""
    return normalise(given) == normalise(question.answer)


def score_round(questions, answers, penalty=0):
    """Score one team's answers to a round.

    `answers` lines up with `questions`; None or a blank string means the
    team passed. From the third correct answer in a row, each one earns a
    bonus point, and each wrong answer costs `penalty` points. Returns the
    score and the number of correct answers.
    """
    if len(answers) != len(questions):
        raise ValueError("one answer per question is needed")
    score = 0
    correct = 0
    streak = 0
    for question, given in zip(questions, answers):
        if given is None or not given.strip():
            streak = 0
            continue
        if is_correct(question, given):
            correct += 1
            streak += 1
            score += question.points
            if streak >= 3:
                score += 1
        else:
            streak = 0
            score -= penalty
    return {"score": max(score, 0), "correct": correct}


def total_score(rounds):
    """Add up the scores of several round results."""
    return sum(result["score"] for result in rounds)


def standings(results):
    """Teams from best to worst; equal totals are ordered by name.

    `results` maps a team name to its list of round results.
    """
    return sorted(results, key=lambda team: (-total_score(results[team]), team))


def scoreboard(results):
    """The standings as printable lines."""
    lines = []
    for place, team in enumerate(standings(results), start=1):
        lines.append(f"{place}. {team}: {total_score(results[team])}")
    return "\n".join(lines)
