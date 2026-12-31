"""Appointment slots for a small clinic. Times are minutes after midnight."""

from dataclasses import dataclass


@dataclass(frozen=True)
class Span:
    """A stretch of the day, from `start` up to but not including `end`."""

    start: int
    end: int


def parse_time(text):
    """Turn '09:30' into minutes after midnight."""
    hours, minutes = text.split(":")
    value = int(hours) * 60 + int(minutes)
    if not 0 <= value < 24 * 60:
        raise ValueError(f"not a time of day: {text}")
    return value


def format_time(value):
    """Turn minutes after midnight back into '09:30'."""
    hours, minutes = divmod(value, 60)
    return f"{hours:02d}:{minutes:02d}"


def overlaps(first, second):
    """Whether two spans share any time."""
    return first.start < second.end and second.start < first.end


def free_slots(opening, bookings, length, *, breaks=(), turnaround=0):
    """Return the start times still open for a `length`-minute appointment.

    `opening` is the span the clinic is open. Slots follow one another from
    opening time, and each must finish by closing time.
    """
    if length <= 0:
        raise ValueError("length must be positive")
    busy = [Span(b.start, b.end + turnaround) for b in bookings]
    busy += list(breaks)
    starts = []
    start = opening.start
    while start + length <= opening.end:
        slot = Span(start, start + length)
        if not any(overlaps(slot, span) for span in busy):
            starts.append(start)
        start += length
    return starts


def first_free(opening, bookings, length):
    """The earliest open start time, or None when the day is full."""
    starts = free_slots(opening, bookings, length)
    return starts[0] if starts else None


def booked_minutes(bookings):
    """Total time taken by appointments."""
    return sum(booking.end - booking.start for booking in bookings)


def day_sheet(opening, bookings, length):
    """The open times as text for the front desk."""
    starts = free_slots(opening, bookings, length)
    if not starts:
        return "No free appointments"
    return ", ".join(format_time(start) for start in starts)
