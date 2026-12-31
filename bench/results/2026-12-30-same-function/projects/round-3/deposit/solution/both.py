"""Interest on savings accounts at a small credit union. Money is in cents."""

from dataclasses import dataclass, field
from datetime import date, timedelta
from decimal import ROUND_HALF_EVEN, Decimal


@dataclass
class Account:
    """A savings account. Rates are yearly fractions, e.g. Decimal("0.02")."""

    owner: str
    rate: Decimal
    movements: list = field(default_factory=list)
    bonus_threshold: int = 0
    bonus_rate: Decimal = Decimal("0")
    rate_changes: list = field(default_factory=list)


def deposit(account, day, cents):
    """Record money paid in."""
    if cents <= 0:
        raise ValueError("deposit must be positive")
    account.movements.append((day, cents))


def balance_on(account, day):
    """The balance at the close of `day`."""
    return sum(cents for when, cents in account.movements if when <= day)


def withdraw(account, day, cents):
    """Record money taken out; overdrafts are refused."""
    if cents <= 0 or cents > balance_on(account, day):
        raise ValueError("cannot withdraw that amount")
    account.movements.append((day, -cents))


def rate_on(account, day):
    """The base rate in force on `day`."""
    rate = account.rate
    for since, changed in sorted(account.rate_changes):
        if since <= day:
            rate = changed
    return rate


def interest_earned(account, start, end):
    """Interest for the days from `start` up to, but not including, `end`."""
    if end < start:
        raise ValueError("end is before start")
    total = Decimal(0)
    day = start
    while day < end:
        balance = balance_on(account, day)
        if balance > 0:
            rate = rate_on(account, day)
            total += balance * rate / 365
            if account.bonus_threshold and balance > account.bonus_threshold:
                total += (balance - account.bonus_threshold) * account.bonus_rate / 365
        day += timedelta(days=1)
    return int(total.quantize(Decimal("1"), rounding=ROUND_HALF_EVEN))


def format_money(cents):
    """Render cents as a decimal amount."""
    sign = "-" if cents < 0 else ""
    whole, part = divmod(abs(cents), 100)
    return f"{sign}{whole}.{part:02d}"


def annual_statement(account, year):
    """Closing balance and interest for one calendar year."""
    start, end = date(year, 1, 1), date(year + 1, 1, 1)
    closing = balance_on(account, date(year, 12, 31))
    interest = interest_earned(account, start, end)
    return f"{account.owner} {year}: balance {format_money(closing)}, interest {format_money(interest)}"
