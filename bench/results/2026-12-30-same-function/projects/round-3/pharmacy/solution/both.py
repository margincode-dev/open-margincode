"""Repeat prescriptions for a neighbourhood pharmacy."""

from dataclasses import dataclass
from datetime import date, timedelta

LEAD_DAYS = 3


@dataclass
class Prescription:
    """A repeat prescription and when it was last dispensed."""

    patient: str
    medicine: str
    quantity: int
    daily_dose: int
    last_filled: date
    refills_left: int


def supply_days(prescription):
    """Whole days that one fill lasts."""
    if prescription.daily_dose <= 0:
        raise ValueError("daily dose must be positive")
    return prescription.quantity // prescription.daily_dose


def is_closed(day, holidays):
    """The counter is shut on Sundays and holidays."""
    return day.weekday() == 6 or day in holidays


def refill_date(prescription, today, holidays=(), trip=None):
    """The day the next refill can be collected, or None if none are left.

    Patients are asked in a few days before the medicine runs out.
    """
    if prescription.refills_left <= 0:
        return None
    supply = supply_days(prescription)
    runs_out = prescription.last_filled + timedelta(days=supply)
    ready = runs_out - timedelta(days=LEAD_DAYS)
    if trip is not None:
        leaves, returns = trip
        if leaves <= ready <= returns:
            ready = leaves - timedelta(days=1)
    day = max(ready, today)
    while is_closed(day, holidays):
        day -= timedelta(days=1)
    if day < today:
        day = today
        while is_closed(day, holidays):
            day += timedelta(days=1)
    return day


def dispense(prescription, day):
    """Record a fill made on `day`."""
    if prescription.refills_left <= 0:
        raise ValueError("no refills left")
    prescription.refills_left -= 1
    prescription.last_filled = day


def reminder(prescription, today):
    """The text message for a patient, or None when nothing is due."""
    day = refill_date(prescription, today)
    if day is None:
        return None
    return f"{prescription.patient}: {prescription.medicine} ready {day:%d %b}"


def due_between(prescriptions, today, until):
    """Prescriptions whose refill date is on or before `until`, soonest first."""
    due = []
    for prescription in prescriptions:
        day = refill_date(prescription, today)
        if day is not None and day <= until:
            due.append((day, prescription.patient, prescription))
    return [item[2] for item in sorted(due, key=lambda item: item[:2])]
