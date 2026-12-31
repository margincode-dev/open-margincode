"""Elo ratings for a chess club."""

from dataclasses import dataclass, replace

K_FACTOR = 20
SCORES = {"1-0": 1.0, "0-1": 0.0, "1/2-1/2": 0.5}


@dataclass(frozen=True)
class Player:
    """A club member and their rating."""

    name: str
    rating: int
    games: int = 0


def expected_score(rating, opponent):
    """Expected score against an opponent, between 0 and 1."""
    return 1 / (1 + 10 ** ((opponent - rating) / 400))


def rate_game(white, black, result):
    """Return both players as they stand after one game.

    `result` is written as on the score sheet: 1-0, 0-1 or 1/2-1/2.
    """
    if result not in SCORES:
        raise ValueError(f"unknown result: {result}")
    score = SCORES[result]
    expected = expected_score(white.rating, black.rating)
    k_white = 40 if white.games < 30 else K_FACTOR
    k_black = 40 if black.games < 30 else K_FACTOR
    change_white = round(k_white * (score - expected))
    change_black = round(k_black * (expected - score))
    new_white = max(white.rating + change_white, 1000)
    new_black = max(black.rating + change_black, 1000)
    return (
        replace(white, rating=new_white, games=white.games + 1),
        replace(black, rating=new_black, games=black.games + 1),
    )


def rate_round(players, pairings):
    """Apply a list of (white, black, result) names to a dict of players."""
    table = dict(players)
    for white, black, result in pairings:
        table[white], table[black] = rate_game(table[white], table[black], result)
    return table


def standings(players):
    """Players from strongest to weakest, names breaking ties."""
    return sorted(players.values(), key=lambda p: (-p.rating, p.name))


def standings_table(players):
    """Numbered standings as text."""
    rows = [f"{i}. {p.name} {p.rating}" for i, p in enumerate(standings(players), 1)]
    return "\n".join(rows)


def rating_gap(first, second):
    """How many points separate two players."""
    return abs(first.rating - second.rating)
