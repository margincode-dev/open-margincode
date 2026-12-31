"""Summaries of a strength training log."""

from dataclasses import dataclass
from datetime import date, timedelta


@dataclass(frozen=True)
class Set:
    """One set of an exercise."""

    day: date
    exercise: str
    reps: int
    weight: float
    unit: str = "kg"
    warmup: bool = False


def week_start(day):
    """The Monday of the week containing `day`."""
    return day - timedelta(days=day.weekday())


def parse_line(line):
    """Read a log line such as '2025-03-03,squat,5,100'."""
    day, exercise, reps, weight = [part.strip() for part in line.split(",")]
    return Set(date.fromisoformat(day), exercise.lower(), int(reps), float(weight))


def training_days(sets):
    """The distinct days with any set, in order."""
    return sorted({s.day for s in sets})


def weekly_volume(sets, monday, bodyweight_kg=None):
    """Volume per exercise (reps times weight) for the week from `monday`.

    Sets logged in pounds are converted. Returns a dict of exercise name to
    volume in kg, to one decimal place.
    """
    end = monday + timedelta(days=7)
    totals = {}
    for s in sets:
        if not monday <= s.day < end:
            continue
        if s.reps <= 0:
            continue
        if s.unit == "kg":
            load = s.weight
        elif s.unit == "lb":
            load = s.weight * 0.45359237
        else:
            raise ValueError(f"unknown unit {s.unit}")
        if load == 0 and bodyweight_kg is not None:
            load = bodyweight_kg
        volume = s.reps * load
        totals[s.exercise] = totals.get(s.exercise, 0) + volume
    return {name: round(value, 1) for name, value in totals.items()}


def heaviest(sets, exercise):
    """The largest weight logged for an exercise, or None."""
    weights = [s.weight for s in sets if s.exercise == exercise]
    return max(weights, default=None)


def report(sets, monday):
    """The week's volume as printable lines, biggest first."""
    volume = weekly_volume(sets, monday)
    ordered = sorted(volume.items(), key=lambda item: (-item[1], item[0]))
    return "\n".join(f"{name}: {value} kg" for name, value in ordered)
