"""Loans, renewals and fines for a town library. All money is in pence."""

from dataclasses import dataclass, field
from datetime import date, timedelta

LOAN_DAYS = 21
MAX_RENEWALS = 2
DAILY_FINE = {"book": 20, "dvd": 50, "game": 75}


@dataclass
class Item:
    """Something on the shelves."""

    title: str
    kind: str
    replacement_price: int


@dataclass
class Loan:
    """One item out to one borrower."""

    item: Item
    borrower: str
    taken: date
    due: date
    renewals: int = 0


@dataclass
class Calendar:
    """Days on which the library does not open."""

    closed_weekdays: tuple = (6,)
    holidays: set = field(default_factory=set)


def is_open(calendar, day):
    """True when the library opens on `day`."""
    return day.weekday() not in calendar.closed_weekdays and day not in calendar.holidays


def next_open_day(calendar, day):
    """The first open day on or after `day`."""
    while not is_open(calendar, day):
        day += timedelta(days=1)
    return day


def lend(item, borrower, today, calendar):
    """Start a loan that falls due on an open day."""
    due = next_open_day(calendar, today + timedelta(days=LOAN_DAYS))
    return Loan(item, borrower, today, due)


def renew(loan, today, calendar):
    """Extend a loan from `today`, if it has renewals left and is not overdue."""
    if loan.renewals >= MAX_RENEWALS:
        raise ValueError("no renewals left")
    if today > loan.due:
        raise ValueError("overdue items cannot be renewed")
    loan.due = next_open_day(calendar, today + timedelta(days=LOAN_DAYS))
    loan.renewals += 1
    return loan


def fine_for(loan, returned_on, calendar):
    """The fine owed for returning `loan` on `returned_on`, in pence."""
    if returned_on < loan.taken:
        raise ValueError("returned before it was taken out")
    days_late = 0
    day = loan.due + timedelta(days=1)
    while day <= returned_on:
        if is_open(calendar, day):
            days_late += 1
        day += timedelta(days=1)
    if days_late == 0:
        return 0
    rate = DAILY_FINE[loan.item.kind]
    fine = days_late * rate
    return min(fine, loan.item.replacement_price)


def format_pence(pence):
    """Render pence as pounds, e.g. 250 -> '2.50'."""
    pounds, rest = divmod(pence, 100)
    return f"{pounds}.{rest:02d}"


def receipt(loan, returned_on, calendar):
    """The line printed when an item comes back."""
    fine = fine_for(loan, returned_on, calendar)
    return f"{loan.item.title} returned by {loan.borrower}: fine {format_pence(fine)}"
