"""Room rates for a small guest house. All money is in whole cents."""

from dataclasses import dataclass
from datetime import date, timedelta

WEEKEND_NIGHTS = (4, 5)


@dataclass
class Room:
    """A room that can be booked."""

    name: str
    nightly: int
    weekend_extra: int = 0
    sleeps: int = 2


def nights_of(check_in, nights):
    """The dates slept, starting with the arrival date."""
    return [check_in + timedelta(days=i) for i in range(nights)]


def is_weekend(night):
    """Friday and Saturday nights count as the weekend."""
    return night.weekday() in WEEKEND_NIGHTS


def stay_price(room, check_in, nights, breakfast_guests=0):
    """Price of a stay of `nights` nights from `check_in`, in cents."""
    if nights < 1:
        raise ValueError("a stay is at least one night")
    total = 0
    for night in nights_of(check_in, nights):
        rate = room.nightly
        if is_weekend(night):
            rate += room.weekend_extra
        total += rate
    if nights >= 7:
        total -= total * 10 // 100
    total += 1200 * breakfast_guests * nights
    return total


def check_out(check_in, nights):
    """The departure date."""
    return check_in + timedelta(days=nights)


def fits(room, guests):
    """Whether the room sleeps this many guests."""
    return 1 <= guests <= room.sleeps


def format_cents(cents):
    """Render cents as a decimal amount, e.g. 1234 -> '12.34'."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def quote(room, check_in, nights):
    """One line quoting a stay."""
    leaving = check_out(check_in, nights).isoformat()
    price = format_cents(stay_price(room, check_in, nights))
    return f"{room.name}, {check_in.isoformat()} to {leaving}: {price}"
