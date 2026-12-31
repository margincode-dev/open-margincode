import unittest
from datetime import datetime, timedelta

from auction.bidding import BidError, Lot, is_open, place_bid, winner

NOW = datetime(2025, 3, 1, 12, 0)


def lot(**kw):
    return Lot("clock", 1000, NOW + timedelta(hours=1), **kw)


class Tests(unittest.TestCase):
    def test_higher_bid_wins(self):
        item = lot()
        place_bid(item, "ana", 1000, NOW)
        place_bid(item, "bo", 2000, NOW)
        self.assertEqual(winner(item, item.closes), "bo")

    def test_low_bid_refused(self):
        with self.assertRaises(BidError):
            place_bid(lot(), "ana", 999, NOW)


if __name__ == "__main__":
    unittest.main()
