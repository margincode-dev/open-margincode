"""Charges for a town centre car park. All money is in cents."""

import math
from dataclasses import dataclass
from datetime import datetime


@dataclass(frozen=True)
class Tariff:
    """Prices for one kind of vehicle."""

    hourly: int
    day_max: int
    grace_minutes: int = 10


TARIFFS = {
    "car": Tariff(hourly=200, day_max=1500),
    "motorbike": Tariff(hourly=100, day_max=600),
    "van": Tariff(hourly=300, day_max=2400),
}


def tariff_for(vehicle):
    """Look up the tariff, rejecting vehicles the car park does not take."""
    try:
        return TARIFFS[vehicle]
    except KeyError:
        raise ValueError(f"no tariff for {vehicle!r}") from None


def stay_minutes(arrived, left):
    """Whole minutes between the two times."""
    if left < arrived:
        raise ValueError("left before arriving")
    return int((left - arrived).total_seconds() // 60)


def parking_fee(arrived, left, vehicle="car", validated_minutes=0):
    """The fee for a stay, charged for every started hour.

    Very short stays are free.
    """
    tariff = tariff_for(vehicle)
    minutes = stay_minutes(arrived, left)
    if minutes <= tariff.grace_minutes:
        return 0
    minutes = max(minutes - validated_minutes, 0)
    days, rest = divmod(minutes, 24 * 60)
    full_day = min(24 * tariff.hourly, tariff.day_max)
    part_day = min(math.ceil(rest / 60) * tariff.hourly, tariff.day_max)
    return days * full_day + part_day


def format_money(cents):
    """Render cents as a decimal amount."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def ticket(plate, arrived, left, vehicle="car"):
    """The text printed at the pay station."""
    fee = parking_fee(arrived, left, vehicle)
    return "\n".join([
        f"Plate: {plate.upper()}",
        f"In:  {arrived:%d/%m %H:%M}",
        f"Out: {left:%d/%m %H:%M}",
        f"Due: {format_money(fee)}",
    ])


def takings(stays):
    """Total fees for a list of (arrived, left, vehicle) stays."""
    return sum(parking_fee(arrived, left, vehicle) for arrived, left, vehicle in stays)
