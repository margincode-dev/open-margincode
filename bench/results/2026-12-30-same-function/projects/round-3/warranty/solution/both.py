"""Deciding appliance warranty claims. All money is in whole cents."""

from dataclasses import dataclass
from datetime import date

GOODWILL_MONTHS = 3
EXCLUDED_FAULTS = {"water damage", "misuse", "cosmetic"}
EXCESS = 2500


@dataclass
class Product:
    """A model we sell."""

    name: str
    price: int
    warranty_months: int = 24


@dataclass
class Claim:
    """A customer's report of a fault."""

    bought: date
    reported: date
    fault: str
    parts: int
    labour: int


@dataclass
class Decision:
    """The outcome of a claim."""

    approved: bool
    payout: int
    reason: str


def months_between(start, end):
    """Whole months completed from `start` to `end`."""
    months = (end.year - start.year) * 12 + end.month - start.month
    if end.day < start.day:
        months -= 1
    return months


def assess_claim(claim, product):
    """Decide a claim and work out what we pay."""
    if claim.reported < claim.bought:
        return Decision(False, 0, "reported before purchase")
    if claim.fault in EXCLUDED_FAULTS:
        return Decision(False, 0, "fault not covered")
    age = months_between(claim.bought, claim.reported)
    if age >= product.warranty_months + GOODWILL_MONTHS:
        return Decision(False, 0, "out of warranty")
    payout = min(claim.parts + claim.labour, product.price)
    reason = "approved"
    if age >= product.warranty_months:
        payout, reason = payout // 2, "goodwill"
    return Decision(True, max(payout - EXCESS, 0), reason)


def total_payout(claims, product):
    """What a batch of claims on one model will cost."""
    return sum(assess_claim(claim, product).payout for claim in claims)


def reasons(claims, product):
    """How many claims ended with each reason."""
    counts = {}
    for claim in claims:
        reason = assess_claim(claim, product).reason
        counts[reason] = counts.get(reason, 0) + 1
    return counts


def letter(claim, product):
    """The short reply sent to the customer."""
    decision = assess_claim(claim, product)
    if not decision.approved:
        return f"Your claim for the {product.name} was declined: {decision.reason}."
    whole, part = divmod(decision.payout, 100)
    return f"Your claim for the {product.name} was approved: {whole}.{part:02d}."
