"""Departure boards for a small branch railway."""

from dataclasses import dataclass

EVERY_DAY = frozenset(range(7))
WEEKDAYS = frozenset(range(5))


@dataclass(frozen=True)
class Service:
    """A train that calls at a station.

    `departs` is 'HH:MM'. `days` holds the weekdays it runs, Monday being 0.
    """

    number: str
    station: str
    departs: str
    destination: str
    days: frozenset = EVERY_DAY


def minutes(clock):
    """Turn 'HH:MM' into minutes after midnight."""
    hours, mins = clock.split(":")
    hours, mins = int(hours), int(mins)
    if not (0 <= hours < 24 and 0 <= mins < 60):
        raise ValueError(f"not a time: {clock!r}")
    return hours * 60 + mins


def stations(timetable):
    """All station names, in alphabetical order."""
    return sorted({service.station for service in timetable})


def next_departures(timetable, station, after, limit=3, day=None):
    """The next trains from `station` leaving at or after `after`.

    With `day` (Monday is 0), only trains running that day are listed.
    Late in the day the list carries on with the following morning.
    """
    if limit < 1:
        raise ValueError("limit must be at least 1")
    start = minutes(after)
    calling = [s for s in timetable if s.station == station]
    if not calling:
        raise KeyError(station)
    calling.sort(key=lambda s: (minutes(s.departs), s.number))
    def runs(service, on):
        return on is None or on % 7 in service.days

    upcoming = [s for s in calling if minutes(s.departs) >= start and runs(s, day)]
    following = None if day is None else day + 1
    tomorrow = [s for s in calling if s not in upcoming and runs(s, following)]
    return (upcoming + tomorrow)[:limit]


def journey_minutes(departs, arrives):
    """Length of a journey; an arrival before departure is the next day."""
    return (minutes(arrives) - minutes(departs)) % (24 * 60)


def board_line(service):
    """One row of the departure board."""
    return f"{service.departs}  {service.number:<5} {service.destination}"


def departure_board(timetable, station, after):
    """The text shown on the platform screen."""
    rows = [board_line(s) for s in next_departures(timetable, station, after)]
    if not rows:
        rows = ["No more trains"]
    return "\n".join([station.upper(), *rows])
