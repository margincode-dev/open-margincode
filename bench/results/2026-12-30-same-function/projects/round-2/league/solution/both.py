"""League tables for a five-a-side football league."""

from dataclasses import dataclass

WIN_POINTS = 3
DRAW_POINTS = 1


@dataclass
class Result:
    """The final score of one match."""

    home: str
    away: str
    home_goals: int
    away_goals: int


@dataclass
class Row:
    """One team's line in the table."""

    team: str
    played: int = 0
    won: int = 0
    drawn: int = 0
    lost: int = 0
    scored: int = 0
    conceded: int = 0
    points: int = 0


def add_match(row, scored, conceded):
    """Count one match in a team's row."""
    row.played += 1
    row.scored += scored
    row.conceded += conceded
    if scored > conceded:
        row.won += 1
        row.points += WIN_POINTS
    elif scored == conceded:
        row.drawn += 1
        row.points += DRAW_POINTS
    else:
        row.lost += 1


def standings(results, deductions=None):
    """Return the table as a list of rows, leaders first."""
    deductions = deductions or {}
    rows = {}
    for result in results:
        if result.home == result.away:
            raise ValueError(f"{result.home} cannot play itself")
        home = rows.setdefault(result.home, Row(result.home))
        away = rows.setdefault(result.away, Row(result.away))
        add_match(home, result.home_goals, result.away_goals)
        add_match(away, result.away_goals, result.home_goals)
    for team, points in deductions.items():
        rows[team].points -= points
    table = list(rows.values())
    table.sort(key=lambda row: (
        -row.points,
        deductions.get(row.team, 0) > 0,
        row.conceded - row.scored,
        -row.scored,
        row.team,
    ))
    return table


def leader(results):
    """The team at the top, or None before the first match."""
    table = standings(results)
    return table[0].team if table else None


def render(table):
    """The table as fixed-width text for the noticeboard."""
    lines = [f"{'Team':<16}{'P':>3}{'W':>3}{'D':>3}{'L':>3}{'Pts':>5}"]
    for row in table:
        lines.append(
            f"{row.team:<16}{row.played:>3}{row.won:>3}"
            f"{row.drawn:>3}{row.lost:>3}{row.points:>5}"
        )
    return "\n".join(lines)
