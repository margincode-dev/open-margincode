"""Bidding on lots in a timed online auction. All money is in whole cents."""

from dataclasses import dataclass, field
from datetime import datetime
from typing import Optional


class BidError(ValueError):
    """A bid that cannot be accepted."""


@dataclass
class Bid:
    """One accepted bid."""

    bidder: str
    amount: int
    at: datetime


@dataclass
class Lot:
    """Something up for auction."""

    title: str
    start_price: int
    closes: datetime
    buy_now: Optional[int] = None
    bids: list = field(default_factory=list)


def leading_bid(lot):
    """The highest bid so far, or None."""
    return max(lot.bids, key=lambda bid: bid.amount, default=None)


def is_open(lot, now):
    """Whether bids are still taken at `now`."""
    return now < lot.closes


def minimum_increment(current):
    """The smallest step up from a bid of `current`."""
    return 100 if current < 10000 else 500


def place_bid(lot, bidder, amount, now):
    """Record a bid on `lot`, or raise BidError."""
    if not is_open(lot, now):
        raise BidError("the lot has closed")
    if amount < lot.start_price:
        raise BidError("below the starting price")
    leader = leading_bid(lot)
    buying = lot.buy_now is not None and amount >= lot.buy_now
    if leader and not buying and amount < leader.amount + minimum_increment(leader.amount):
        raise BidError("below the minimum increment")
    if buying:
        amount = lot.buy_now
        lot.closes = now
    bid = Bid(bidder, amount, now)
    lot.bids.append(bid)
    return bid


def winner(lot, now):
    """The winning bidder once the lot has closed, else None."""
    leader = leading_bid(lot)
    if is_open(lot, now) or leader is None:
        return None
    return leader.bidder


def history(lot):
    """Bids as text lines, newest first."""
    return [f"{bid.bidder}: {bid.amount / 100:.2f}" for bid in reversed(lot.bids)]
