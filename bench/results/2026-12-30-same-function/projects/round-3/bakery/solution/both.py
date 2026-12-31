"""Planning the single deck oven of a neighbourhood bakery.

Times are whole minutes after midnight.
"""

from dataclasses import dataclass

CHANGE_MINUTES = 10


@dataclass
class Batch:
    """A tray load waiting for the oven."""

    name: str
    minutes: int
    celsius: int
    ready: int = 0


@dataclass
class Slot:
    """When a batch is in the oven."""

    name: str
    begin: int
    end: int


def clock(minute):
    """Render a minute of the day as 'HH:MM'."""
    hours, rest = divmod(minute, 60)
    return f"{hours:02d}:{rest:02d}"


def parse_clock(text):
    """The inverse of `clock`."""
    hours, rest = text.split(":")
    return int(hours) * 60 + int(rest)


def plan_oven(batches, opening):
    """Give each batch a slot, in the order listed.

    The oven is free from `opening` and holds one batch at a time.
    A change of temperature takes CHANGE_MINUTES, which may pass while
    waiting, and no batch goes in before it is ready.
    """
    slots = []
    free = opening
    previous = None
    for batch in batches:
        begin = free
        if previous is not None and batch.celsius != previous:
            begin += CHANGE_MINUTES
        previous = batch.celsius
        begin = max(begin, batch.ready)
        end = begin + batch.minutes
        slots.append(Slot(batch.name, begin, end))
        free = end
    return slots


def finish_time(slots, opening):
    """When the last batch comes out."""
    return slots[-1].end if slots else opening


def busy_minutes(slots):
    """Total time with something in the oven."""
    return sum(slot.end - slot.begin for slot in slots)


def late_batches(slots, deadline):
    """Names of the batches that come out after `deadline`."""
    return [slot.name for slot in slots if slot.end > deadline]


def total_by_temperature(batches):
    """Baking minutes wanted at each temperature."""
    totals = {}
    for batch in batches:
        totals[batch.celsius] = totals.get(batch.celsius, 0) + batch.minutes
    return totals


def rota(slots):
    """The sheet pinned beside the oven."""
    return "\n".join(f"{clock(s.begin)}-{clock(s.end)} {s.name}" for s in slots)
