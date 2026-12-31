"""Charges for a tool hire counter. All money is in whole cents."""

from dataclasses import dataclass
from datetime import date


@dataclass
class Tool:
    """A tool on the shelf."""

    code: str
    name: str
    day_rate: int
    week_rate: int
    deposit: int = 0


@dataclass
class Hire:
    """One tool out to one customer."""

    tool: Tool
    customer: str
    out: date
    back: date


def hire_days(out, back):
    """Days charged for; a same-day return counts as one."""
    if back < out:
        raise ValueError("returned before it went out")
    return max((back - out).days, 1)


def hire_charge(tool, out, back, waiver=False):
    """The price of hiring `tool` from `out` until `back`.

    The deposit is not included.
    """
    days = hire_days(out, back)
    weeks, rest = divmod(days, 7)
    charge = weeks * tool.week_rate + min(rest * tool.day_rate, tool.week_rate)
    if waiver:
        charge += charge * 10 // 100
    return charge


def money(cents):
    """Cents as a decimal amount."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def price_label(tool):
    """The shelf label for a tool."""
    return f"{tool.name}: {money(tool.day_rate)} a day, {money(tool.week_rate)} a week"


def due_at_counter(hire):
    """What is taken when the tool goes out: charge and deposit."""
    return hire_charge(hire.tool, hire.out, hire.back) + hire.tool.deposit


def receipt(hire):
    """One line for the customer's receipt."""
    charge = money(hire_charge(hire.tool, hire.out, hire.back))
    return f"{hire.customer}: {hire.tool.name} {charge}"
