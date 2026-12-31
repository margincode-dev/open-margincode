import unittest
from datetime import datetime, timedelta

from auction.bidding import BidError, Lot, is_open, place_bid, winner

NOW = datetime(2025, 3, 1, 12, 0)


def lot(**kw):
    return Lot("clock", 1000, NOW + timedelta(hours=1), **kw)


class Tests(unittest.TestCase):
    def test_buy_now_needs_no_increment(self):
        item = lot(buy_now=5000)
        place_bid(item, "ana", 4950, NOW)
        self.assertEqual(place_bid(item, "bo", 5000, NOW).amount, 5000)
        self.assertEqual(winner(item, NOW), "bo")

    def test_increment_still_applies_below_buy_now(self):
        item = lot(buy_now=5000)
        place_bid(item, "ana", 2000, NOW)
        with self.assertRaises(BidError):
            place_bid(item, "bo", 2050, NOW)
        self.assertTrue(is_open(item, NOW))


if __name__ == "__main__":
    unittest.main()
