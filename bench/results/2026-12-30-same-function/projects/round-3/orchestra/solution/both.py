"""Rehearsal planning for a community orchestra. All times are in minutes."""

from dataclasses import dataclass

MIN_SLOT = 10
BREAK_MINUTES = 15
BREAK_TITLE = "Break"
MAX_STRETCH = 75


@dataclass
class Piece:
    """A work on the programme and the rehearsal time the conductor wants."""

    title: str
    minutes: int
    players: int = 0


@dataclass
class Slot:
    """One entry in a rehearsal plan."""

    start: int
    title: str
    minutes: int


def plan_rehearsal(pieces, minutes):
    """Fit pieces, in the order given, into a rehearsal of `minutes`."""
    plan = []
    clock = 0
    stretch = 0
    for piece in pieces:
        rest = BREAK_MINUTES if stretch + piece.minutes > MAX_STRETCH else 0
        length = min(piece.minutes, minutes - clock - rest)
        if length < piece.minutes and length < MIN_SLOT:
            continue
        if rest:
            plan.append(Slot(clock, BREAK_TITLE, rest))
            clock += rest
            stretch = 0
        plan.append(Slot(clock, piece.title, length))
        clock += length
        stretch += length
    return plan


def clock_time(start_hour, offset):
    """Wall-clock time `offset` minutes after the rehearsal starts."""
    hours, minutes = divmod(start_hour * 60 + offset, 60)
    return f"{hours % 24:02d}:{minutes:02d}"


def rehearsed_minutes(plan):
    """Time spent playing in a plan."""
    return sum(slot.minutes for slot in plan if slot.title != BREAK_TITLE)


def left_out(pieces, plan):
    """Titles of the pieces that did not make it into the plan."""
    planned = {slot.title for slot in plan}
    return [piece.title for piece in pieces if piece.title not in planned]


def format_plan(plan, start_hour=19):
    """The plan as lines for the noticeboard."""
    return "\n".join(
        f"{clock_time(start_hour, slot.start)}  {slot.title} ({slot.minutes} min)"
        for slot in plan
    )
