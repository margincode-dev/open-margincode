"""Stop planning for a single passenger lift."""

UP = 1
DOWN = -1

SECONDS_PER_FLOOR = 3
SECONDS_PER_STOP = 8


def parse_calls(text):
    """Read button presses such as '3, 7,1' into a list of floors."""
    return [int(part) for part in text.split(",") if part.strip()]


def plan_stops(current, direction, calls, closed=(), priority=None):
    """The floors to stop at, in order.

    The lift finishes its current direction before turning round.
    The floor it is standing at needs no stop.
    Floors in `closed` are skipped. A `priority` floor that is open is
    served before anything else.
    """
    wanted = set(calls)
    wanted.discard(current)
    wanted -= set(closed)
    above = sorted(floor for floor in wanted if floor > current)
    below = sorted((floor for floor in wanted if floor < current), reverse=True)
    if direction == DOWN:
        stops = below + above
    else:
        stops = above + below
    if priority is not None and priority not in {current, *closed}:
        stops = [priority] + [floor for floor in stops if floor != priority]
    return stops


def floors_travelled(current, stops):
    """Number of floors passed while serving `stops` in order."""
    total = 0
    for stop in stops:
        total += abs(stop - current)
        current = stop
    return total


def trip_seconds(current, stops):
    """Estimated time to serve every stop."""
    moving = floors_travelled(current, stops) * SECONDS_PER_FLOOR
    return moving + len(stops) * SECONDS_PER_STOP


def next_direction(current, stops, direction):
    """Which way the lift will set off."""
    if not stops:
        return direction
    return UP if stops[0] > current else DOWN


def floor_name(floor):
    """The label shown on the display."""
    if floor == 0:
        return "G"
    if floor < 0:
        return f"B{-floor}"
    return str(floor)


def display(current, stops):
    """The text for the panel in the car."""
    if not stops:
        return f"{floor_name(current)}: idle"
    queue = " ".join(floor_name(stop) for stop in stops)
    return f"{floor_name(current)}: {queue}"
