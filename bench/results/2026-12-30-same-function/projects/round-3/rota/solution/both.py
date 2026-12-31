"""Shift rota for the volunteers of a food bank."""

from dataclasses import dataclass, field
from datetime import date, time


@dataclass
class Volunteer:
    """Someone who helps out, the weekdays they can come and what they are trained for."""

    name: str
    weekdays: set = field(default_factory=set)
    skills: set = field(default_factory=set)


@dataclass
class Shift:
    """One slot of work that needs one person."""

    id: str
    day: date
    start: time
    skill: str = ""


def can_cover(volunteer, shift):
    """True if the volunteer is free that weekday and has the skill needed."""
    if shift.day.weekday() not in volunteer.weekdays:
        return False
    return not shift.skill or shift.skill in volunteer.skills


def fill_rota(shifts, volunteers, max_shifts=None):
    """Give each shift a volunteer, sharing the work evenly.

    Returns {shift id: name, or None if nobody can take it}.
    """
    load = {v.name: 0 for v in volunteers}
    rota = {}
    busy = set()
    for shift in sorted(shifts, key=lambda s: (s.day, s.start)):
        able = [
            v for v in volunteers
            if can_cover(v, shift)
            and (v.name, shift.day) not in busy
            and (max_shifts is None or load[v.name] < max_shifts)
        ]
        if not able:
            rota[shift.id] = None
            continue
        pick = min(able, key=lambda v: (load[v.name], v.name))
        rota[shift.id] = pick.name
        load[pick.name] += 1
        busy.add((pick.name, shift.day))
    return rota


def gaps(rota):
    """Ids of the shifts still without anyone."""
    return sorted(shift_id for shift_id, name in rota.items() if name is None)


def shifts_for(rota, name):
    """Ids of the shifts given to one volunteer."""
    return sorted(shift_id for shift_id, who in rota.items() if who == name)


def notice(rota, shifts):
    """Text for the board in the hall, one line per shift."""
    ordered = sorted(shifts, key=lambda s: (s.day, s.start))
    return "\n".join(
        f"{s.day:%a %d %b} {s.start:%H:%M}  {rota.get(s.id) or 'NEEDED'}" for s in ordered
    )
