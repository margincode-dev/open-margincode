"""Observing queue for a small robotic telescope."""

import math
from dataclasses import dataclass

MIN_ALTITUDE = 30.0
MOON_LIMIT = 30.0
SLEW_MINUTES = 5


@dataclass
class Target:
    """An object someone asked to have observed. Angles are in degrees."""

    name: str
    ra: float
    dec: float
    minutes: int
    priority: int = 1


@dataclass
class Night:
    """The site and the sky for one night."""

    latitude: float
    minutes: int
    moon_ra: float = 0.0
    moon_dec: float = 0.0


def peak_altitude(target, latitude):
    """Altitude of the target when it crosses the meridian."""
    return 90.0 - abs(latitude - target.dec)


def separation(ra1, dec1, ra2, dec2):
    """Angle between two points on the sky."""
    r1, d1, r2, d2 = map(math.radians, (ra1, dec1, ra2, dec2))
    cosine = (math.sin(d1) * math.sin(d2)
              + math.cos(d1) * math.cos(d2) * math.cos(r1 - r2))
    return math.degrees(math.acos(max(-1.0, min(1.0, cosine))))


def observing_queue(targets, night):
    """Names of the targets to observe tonight, in order.

    Higher priority goes first; the queue ends at the first target that will not fit.
    """
    queue = []
    remaining = night.minutes
    for target in sorted(targets, key=lambda t: (-t.priority, t.ra)):
        if peak_altitude(target, night.latitude) < MIN_ALTITUDE:
            continue
        if separation(target.ra, target.dec, night.moon_ra, night.moon_dec) < MOON_LIMIT:
            continue
        cost = target.minutes + (SLEW_MINUTES if queue else 0)
        if cost > remaining:
            break
        queue.append(target.name)
        remaining -= cost
    return queue


def requested_minutes(targets):
    """Exposure time asked for, across all targets."""
    return sum(t.minutes for t in targets)


def queue_report(targets, night):
    """A short log entry for the night."""
    queue = observing_queue(targets, night)
    if not queue:
        return "nothing to observe"
    return f"{len(queue)} of {len(targets)} targets: {', '.join(queue)}"
