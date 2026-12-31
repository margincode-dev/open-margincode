"""Harvest batches brought in by growers. Weights are in grams, money in whole cents."""

from dataclasses import dataclass

CRATE_TARE_G = 1800


@dataclass
class Batch:
    """One delivery of grapes from one parcel."""

    grower: str
    variety: str
    gross_g: int
    crates: int
    brix: float
    damaged_g: int = 0


def net_weight(batch):
    """Fruit weight without the crates, in grams."""
    return max(batch.gross_g - batch.crates * CRATE_TARE_G, 0)


def batch_payment(batch, cents_per_kg):
    """What the grower is owed for one batch, in cents.

    The crates are not paid for.
    """
    if cents_per_kg < 0:
        raise ValueError("price cannot be negative")
    weight = max(net_weight(batch) - batch.damaged_g, 0)
    amount = weight * cents_per_kg // 1000
    if batch.brix >= 24:
        amount += amount * 8 // 100
    return amount


def grower_total(batches, grower, cents_per_kg):
    """Total owed to one grower across their batches."""
    return sum(batch_payment(b, cents_per_kg) for b in batches if b.grower == grower)


def variety_weights(batches):
    """Net grams received for each variety."""
    totals = {}
    for batch in batches:
        totals[batch.variety] = totals.get(batch.variety, 0) + net_weight(batch)
    return totals


def average_brix(batches):
    """Sugar level across batches, weighted by net weight."""
    weight = sum(net_weight(b) for b in batches)
    if not weight:
        return 0.0
    return sum(b.brix * net_weight(b) for b in batches) / weight


def receipt_line(batch, cents_per_kg):
    """One line for the grower's receipt."""
    paid = batch_payment(batch, cents_per_kg)
    kilos = net_weight(batch) / 1000
    return f"{batch.grower} {batch.variety} {kilos:.1f} kg: {paid / 100:.2f}"
