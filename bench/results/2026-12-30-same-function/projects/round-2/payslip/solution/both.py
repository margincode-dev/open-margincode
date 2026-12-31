"""Weekly payslips for hourly staff. All money is in whole pence."""

from dataclasses import dataclass

STANDARD_HOURS = 40
TAX_PERCENT = 20
WEEKLY_ALLOWANCE = 24100


@dataclass
class Employee:
    """Someone paid by the hour."""

    name: str
    hourly_rate: int
    pension_percent: int = 0


@dataclass
class Payslip:
    """What one employee is paid for one week."""

    name: str
    hours: float
    gross: int
    pension: int
    tax: int
    net: int


def income_tax(taxable):
    """Tax on one week's taxable pay."""
    above = max(taxable - WEEKLY_ALLOWANCE, 0)
    return above * TAX_PERCENT // 100


def build_payslip(employee, hours):
    """Work out the payslip for `hours` worked in one week."""
    if hours < 0:
        raise ValueError("hours cannot be negative")
    overtime = max(hours - STANDARD_HOURS, 0)
    gross = int(employee.hourly_rate * (hours + overtime * 0.5))
    basic = int(employee.hourly_rate * min(hours, STANDARD_HOURS))
    pension = basic * employee.pension_percent // 100
    tax = income_tax(gross - pension)
    net = gross - pension - tax
    return Payslip(
        name=employee.name,
        hours=hours,
        gross=gross,
        pension=pension,
        tax=tax,
        net=net,
    )


def total_net(payslips):
    """What the bank transfer for the whole run comes to."""
    return sum(slip.net for slip in payslips)


def format_pence(pence):
    """Render pence as pounds, e.g. 1234 -> '12.34'."""
    pounds, rest = divmod(pence, 100)
    return f"{pounds}.{rest:02d}"


def render(slip):
    """The payslip as the text that is emailed out."""
    rows = [
        ("Gross", slip.gross),
        ("Pension", slip.pension),
        ("Tax", slip.tax),
        ("Net", slip.net),
    ]
    lines = [f"{slip.name} ({slip.hours} hours)"]
    lines += [f"{label:<8}{format_pence(value):>10}" for label, value in rows]
    return "\n".join(lines)
