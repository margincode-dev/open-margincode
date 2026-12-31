"""Charges for a tolled motorway. Money is in whole cents."""

from dataclasses import dataclass
from datetime import datetime

# Cents per kilometre for each vehicle class.
RATES = {"motorcycle": 6, "car": 12, "van": 17, "truck": 31}
EXEMPT = {"ambulance", "fire"}

# Length of each section in kilometres.
SECTIONS = {"north": 14, "river": 6, "airport": 9, "south": 21}

VIDEO_FEE = 180
NIGHT_PERCENT_OFF = 25


@dataclass
class Trip:
    """One journey recorded by the gantries."""

    plate: str
    vehicle: str
    entered: datetime
    sections: tuple
    tag: bool = True


def is_night(moment):
    """Night runs from 22:00 up to 06:00."""
    return moment.hour >= 22 or moment.hour < 6


def distance(sections):
    """Kilometres covered by the listed sections."""
    return sum(SECTIONS[name] for name in sections)


def toll_charge(trip):
    """What a trip costs, in cents.

    Emergency vehicles travel free.
    Trips entered at night are discounted. Vehicles without a tag then
    pay the video fee in full.
    """
    if trip.vehicle in EXEMPT:
        return 0
    rate = RATES[trip.vehicle]
    charge = rate * distance(trip.sections)
    if is_night(trip.entered):
        charge = charge * (100 - NIGHT_PERCENT_OFF) // 100
    if not trip.tag:
        charge += VIDEO_FEE
    return charge


def account_total(trips, plate):
    """Sum of the charges for one number plate."""
    return sum(toll_charge(trip) for trip in trips if trip.plate == plate)


def busiest_section(trips):
    """The section driven most often, or None."""
    counts = {}
    for trip in trips:
        for name in trip.sections:
            counts[name] = counts.get(name, 0) + 1
    return max(counts, key=counts.get, default=None)


def euros(cents):
    """Render cents as euros, e.g. 305 -> '3.05 EUR'."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d} EUR"


def receipt(trip):
    """One line for the monthly statement."""
    when = trip.entered.strftime("%d.%m %H:%M")
    return f"{trip.plate} {when} {distance(trip.sections)} km {euros(toll_charge(trip))}"
