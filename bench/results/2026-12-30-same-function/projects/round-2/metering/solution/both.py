"""Electricity bills from meter readings. Money is in Decimal pounds."""

from dataclasses import dataclass
from datetime import date
from decimal import ROUND_HALF_UP, Decimal

PENNY = Decimal("0.01")


@dataclass(frozen=True)
class Reading:
    """The register value shown on a meter on one day, in whole kWh."""

    day: date
    kwh: int


@dataclass(frozen=True)
class Tariff:
    """Prices for one supply."""

    unit_rate: Decimal
    daily_charge: Decimal
    threshold: int | None = None
    second_rate: Decimal | None = None


def money(value):
    """Round to whole pence, halves upwards."""
    return value.quantize(PENNY, rounding=ROUND_HALF_UP)


def sort_readings(readings):
    """Readings in date order; two readings on one day are refused."""
    ordered = sorted(readings, key=lambda r: r.day)
    for first, second in zip(ordered, ordered[1:]):
        if first.day == second.day:
            raise ValueError(f"two readings on {first.day}")
    return ordered


def bill(readings, tariff, register_max=None):
    """Work out the bill for the readings, with any second price step.

    Returns the days billed, the units used and the amount.
    """
    ordered = sort_readings(readings)
    if len(ordered) < 2:
        raise ValueError("need at least two readings")
    units = 0
    for previous, current in zip(ordered, ordered[1:]):
        used = current.kwh - previous.kwh
        if used < 0:
            if register_max is None:
                raise ValueError(f"reading went backwards on {current.day}")
            used += register_max + 1
        units += used
    days = (ordered[-1].day - ordered[0].day).days
    if tariff.threshold is None:
        energy = units * tariff.unit_rate
    else:
        first = min(units, tariff.threshold)
        energy = first * tariff.unit_rate + (units - first) * tariff.second_rate
    standing = days * tariff.daily_charge
    total = money(energy + standing)
    return {"days": days, "units": units, "total": total}


def average_daily_units(result):
    """Units per day of a bill, to one decimal place."""
    return round(result["units"] / result["days"], 1)


def render(account, result):
    """A one-line summary for the customer."""
    return (f"{account}: {result['units']} kWh over {result['days']} days, "
            f"GBP {result['total']}")
