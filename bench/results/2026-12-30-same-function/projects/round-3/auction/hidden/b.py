import unittest
from datetime import datetime, timedelta

from auction.bidding import BidError, Lot, is_open, place_bid, winner

NOW = datetime(2025, 3, 1, 12, 0)


def lot(**kw):
    return Lot("clock", 1000, NOW + timedelta(hours=1), **kw)


class Tests(unittest.TestCase):
    def test_buy_now_closes(self):
        item = lot(buy_now=5000)
        self.assertEqual(place_bid(item, "ana", 6000, NOW).amount, 5000)
        self.assertFalse(is_open(item, NOW))
        self.assertEqual(winner(item, NOW), "ana")

    def test_below_buy_now_stays_open(self):
        item = lot(buy_now=5000)
        place_bid(item, "ana", 4999, NOW)
        self.assertTrue(is_open(item, NOW))


if __name__ == "__main__":
    unittest.main()
