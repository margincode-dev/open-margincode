"""Reorder planning for a small warehouse. Quantities are single units."""

from dataclasses import dataclass

COVER_DAYS = 7


@dataclass
class Item:
    """A stocked product."""

    sku: str
    on_hand: int
    on_order: int
    lead_days: int
    pack_size: int = 1
    max_stock: int = 10_000


def daily_rate(sales):
    """Average units sold per day, rounded up; 0 for no history."""
    if not sales:
        return 0
    return -(-sum(sales) // len(sales))


def available(item):
    """Units in the warehouse or already on their way."""
    return item.on_hand + item.on_order


def reorder_quantity(item, sales):
    """How many units of `item` to order today.

    Enough to cover the supplier's lead time plus COVER_DAYS.
    """
    needed = daily_rate(sales) * (item.lead_days + COVER_DAYS)
    short = needed - available(item)
    if short <= 0:
        return 0
    packs = -(-short // item.pack_size)
    room = item.max_stock - available(item)
    packs = max(min(packs, room // item.pack_size), 0)
    return packs * item.pack_size


def days_of_cover(item, sales):
    """Whole days the available stock will last, or None without sales."""
    rate = daily_rate(sales)
    if rate == 0:
        return None
    return available(item) // rate


def plan(items, history):
    """Map each SKU that needs ordering to its quantity."""
    orders = {}
    for item in items:
        quantity = reorder_quantity(item, history.get(item.sku, []))
        if quantity:
            orders[item.sku] = quantity
    return orders


def urgent(items, history):
    """SKUs that run out before a delivery could arrive."""
    found = []
    for item in items:
        cover = days_of_cover(item, history.get(item.sku, []))
        if cover is not None and cover < item.lead_days:
            found.append(item.sku)
    return found
