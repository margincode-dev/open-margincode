"""Invoices for a small workshop. All money is in whole cents."""

from dataclasses import dataclass, field
from datetime import date, timedelta


@dataclass
class Line:
    """One billed item."""

    description: str
    quantity: int
    unit_price: int


@dataclass
class Entry:
    """Money received, or a credit note, on a given day."""

    amount: int
    date: date


@dataclass
class Invoice:
    """An invoice with its lines, payments and credit notes."""

    number: str
    issued: date
    due: date
    lines: list = field(default_factory=list)
    payments: list = field(default_factory=list)
    credits: list = field(default_factory=list)


def subtotal(lines):
    """Sum of all lines, in cents."""
    return sum(line.quantity * line.unit_price for line in lines)


def amount_due(invoice, today):
    """Return what the customer owes on `today`, in cents.

    Payments dated after `today` are not counted yet.
    """
    total = subtotal(invoice.lines)
    paid = sum(p.amount for p in invoice.payments if p.date <= today)
    credited = sum(c.amount for c in invoice.credits if c.date <= today)
    balance = total - paid - credited
    if balance > 0 and days_overdue(invoice, today) > 30:
        balance += balance * 2 // 100
    return max(balance, 0)


def due_date(issued, terms_days=14):
    """The due date for an invoice issued on `issued`."""
    return issued + timedelta(days=terms_days)


def days_overdue(invoice, today):
    """Days past the due date, never negative."""
    return max((today - invoice.due).days, 0)


def format_cents(cents):
    """Render cents as a decimal amount, e.g. 1234 -> '12.34'."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def statement_line(invoice, today):
    """One line for the customer statement."""
    owed = format_cents(amount_due(invoice, today))
    return f"{invoice.number} due {invoice.due.isoformat()}: {owed}"
