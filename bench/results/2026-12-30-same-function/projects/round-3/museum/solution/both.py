"""Timed entry for a small town museum."""

from dataclasses import dataclass
from datetime import date, time

CAPACITY = 30
CLOSED_DAY = 0  # Monday
WALK_IN_PLACES = 5
SLOT_STARTS = (time(10, 0), time(11, 30), time(13, 0), time(14, 30), time(16, 0))


@dataclass
class Booking:
    """A group that has reserved places in one slot."""

    name: str
    day: date
    start: time
    visitors: int


def is_open(day):
    """True if the museum opens on `day`."""
    return day.weekday() != CLOSED_DAY


def booked(day, start, bookings):
    """Number of visitors already booked into a slot."""
    return sum(b.visitors for b in bookings if b.day == day and b.start == start)


def free_slots(day, bookings, capacity=CAPACITY, party_size=1):
    """List (start, places_left) for each slot on `day` that can be booked."""
    if not is_open(day):
        return []
    slots = []
    for start in SLOT_STARTS:
        taken = booked(day, start, bookings)
        held = WALK_IN_PLACES if day.weekday() >= 5 else 0
        left = capacity - held - taken
        if left >= party_size:
            slots.append((start, left))
    return slots


def book(bookings, name, day, start, visitors):
    """Add a booking and return it, or raise ValueError if it does not fit."""
    if visitors < 1:
        raise ValueError("a booking needs at least one visitor")
    if not is_open(day) or start not in SLOT_STARTS:
        raise ValueError("no such slot")
    if booked(day, start, bookings) + visitors > CAPACITY:
        raise ValueError("slot is full")
    booking = Booking(name, day, start, visitors)
    bookings.append(booking)
    return booking


def day_sheet(day, bookings):
    """Printable list of the bookings for the front desk."""
    rows = sorted((b for b in bookings if b.day == day), key=lambda b: (b.start, b.name))
    return "\n".join(f"{b.start:%H:%M}  {b.name} ({b.visitors})" for b in rows)
