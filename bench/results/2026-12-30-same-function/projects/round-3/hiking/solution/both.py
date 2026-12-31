"""Walking time estimates for day routes."""

import math
from dataclasses import dataclass, field

REST_MINUTES = 10
MINUTES_PER_KM = 12
ASCENT_PER_MINUTE = 10
WINTER_FACTOR = 1.25


@dataclass
class Leg:
    """One section of a route."""

    name: str
    km: float
    ascent_m: int = 0


@dataclass
class Route:
    """A named walk made of legs."""

    name: str
    legs: list = field(default_factory=list)
    winter: bool = False


def total_km(route):
    """The length of the route."""
    return sum(leg.km for leg in route.legs)


def total_ascent(route):
    """Metres climbed over the whole route."""
    return sum(leg.ascent_m for leg in route.legs)


def round_up(minutes, step):
    """Round up to the next multiple of `step`."""
    return math.ceil(round(minutes, 6) / step) * step


def estimate_minutes(route, pace=1.0):
    """Estimated time for a route, rounded up to five minutes.

    A `pace` above 1 means a slower walker.
    """
    moving = 0.0
    for leg in route.legs:
        moving += leg.km * MINUTES_PER_KM
        moving += leg.ascent_m / ASCENT_PER_MINUTE
    moving *= pace
    if route.winter:
        moving *= WINTER_FACTOR
    rests = int(round(moving, 6) // 60) * REST_MINUTES
    return round_up(moving + rests, 5)


def as_clock(minutes):
    """Render minutes as hours and minutes."""
    hours, rest = divmod(minutes, 60)
    return f"{hours}h {rest:02d}m"


def summary(route, pace=1.0):
    """One line for the route card."""
    return (
        f"{route.name}: {total_km(route):.1f} km, {total_ascent(route)} m up, "
        f"{as_clock(estimate_minutes(route, pace))}"
    )
