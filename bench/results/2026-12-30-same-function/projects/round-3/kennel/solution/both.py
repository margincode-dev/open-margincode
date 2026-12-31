"""Prices for a small boarding kennel. All money is in whole cents."""

from dataclasses import dataclass, field
from datetime import date

MEDICATION_FEE = 300
RATES = {"small": 2500, "medium": 3200, "large": 4100}
LATE_PICKUP_FEE = 1500
SIBLING_PERCENT = 25


@dataclass
class Dog:
    """A guest."""

    name: str
    weight_kg: float
    medication: bool = False


@dataclass
class Booking:
    """One household's stay."""

    owner: str
    arrive: date
    leave: date
    dogs: list = field(default_factory=list)
    late_pickup: bool = False


def size_of(weight_kg):
    """The price band for a dog of this weight."""
    if weight_kg < 10:
        return "small"
    if weight_kg < 25:
        return "medium"
    return "large"


def count_nights(arrive, leave):
    """Nights between two dates; a stay is at least one night."""
    if leave < arrive:
        raise ValueError("leave is before arrive")
    return max((leave - arrive).days, 1)


def stay_cost(booking):
    """The full price of a booking, in cents."""
    nights = count_nights(booking.arrive, booking.leave)
    total = 0
    dogs = sorted(booking.dogs, key=lambda d: RATES[size_of(d.weight_kg)], reverse=True)
    for position, dog in enumerate(dogs):
        nightly = RATES[size_of(dog.weight_kg)]
        if position > 0:
            nightly -= nightly * SIBLING_PERCENT // 100
        if dog.medication:
            nightly += MEDICATION_FEE
        total += nightly * nights
    if booking.late_pickup:
        total += LATE_PICKUP_FEE
    return total


def deposit(booking):
    """The amount taken when the booking is made: a fifth of the cost."""
    return stay_cost(booking) // 5


def format_cents(cents):
    """Render cents as a decimal amount."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def receipt(booking):
    """A one-line receipt for the owner."""
    names = ", ".join(dog.name for dog in booking.dogs)
    return f"{booking.owner} ({names}): {format_cents(stay_cost(booking))}"
