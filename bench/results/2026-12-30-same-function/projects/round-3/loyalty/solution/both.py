"""Loyalty points for a neighbourhood shop. All money is in whole cents."""

from dataclasses import dataclass, field

BIG_BASKET = 5000
BIG_BASKET_BONUS = 25
NO_POINTS = {"gift card", "stamps", "deposit"}
POINTS_PER_REWARD = 500
REWARD_CENTS = 500
TIER_PERCENT = {"silver": 125, "gold": 150}


@dataclass
class Item:
    """One line on the till."""

    name: str
    category: str
    price: int
    quantity: int = 1


@dataclass
class Purchase:
    """A basket, with any voucher handed over."""

    items: list = field(default_factory=list)
    voucher: int = 0


@dataclass
class Member:
    """A card holder."""

    name: str
    tier: str = "basic"
    balance: int = 0


def points_for(purchase, member):
    """Points earned by a basket: one for each whole unit of currency."""
    spend = 0
    for item in purchase.items:
        if item.category in NO_POINTS:
            continue
        spend += item.price * item.quantity
    spend = max(spend - purchase.voucher, 0)
    percent = TIER_PERCENT.get(member.tier, 100)
    points = spend * percent // 10000
    if spend >= BIG_BASKET:
        points += BIG_BASKET_BONUS
    return points


def add_purchase(member, purchase):
    """Credit a member's card and return the new balance."""
    member.balance += points_for(purchase, member)
    return member.balance


def rewards_available(member):
    """How many rewards the balance covers."""
    return member.balance // POINTS_PER_REWARD


def redeem(member):
    """Spend one reward's worth of points and return the voucher value."""
    if rewards_available(member) < 1:
        raise ValueError("not enough points")
    member.balance -= POINTS_PER_REWARD
    return REWARD_CENTS


def slip(member, purchase):
    """The line printed under the till receipt."""
    earned = points_for(purchase, member)
    return f"{member.name}: {earned} points today, {member.balance} on your card"
