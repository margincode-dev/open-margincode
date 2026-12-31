"""Monthly commission for a sales team. Money is in whole cents."""

from dataclasses import dataclass

BASE_PERCENT = 5


@dataclass
class Sale:
    """One sale credited to a representative."""

    rep: str
    amount: int
    month: str
    returned: bool = False


def sales_for(sales, rep, month):
    """The sales of one representative in one month, such as '2025-03'."""
    return [s for s in sales if s.rep == rep and s.month == month]


def monthly_commission(sales, rep, month):
    """Commission earned by `rep` for `month`, in cents.

    Returned sales do not count towards the total.
    """
    own = sales_for(sales, rep, month)
    if not own:
        return 0
    total = sum(s.amount for s in own if not s.returned)
    commission = total * BASE_PERCENT // 100
    if total > 2_000_000:
        commission += (total - 2_000_000) * 3 // 100
    return commission


def team_commissions(sales, month):
    """Commission for every representative who sold in the month."""
    reps = sorted({s.rep for s in sales if s.month == month})
    return {rep: monthly_commission(sales, rep, month) for rep in reps}


def top_seller(sales, month):
    """Name of the representative with the highest gross sales, or None."""
    totals = {}
    for sale in sales:
        if sale.month == month:
            totals[sale.rep] = totals.get(sale.rep, 0) + sale.amount
    if not totals:
        return None
    return max(sorted(totals), key=totals.get)


def format_cents(cents):
    """Render cents as a decimal amount."""
    whole, part = divmod(cents, 100)
    return f"{whole}.{part:02d}"


def payslip_line(sales, rep, month):
    """One line for the payslip."""
    earned = format_cents(monthly_commission(sales, rep, month))
    return f"{rep} {month} commission {earned}"
