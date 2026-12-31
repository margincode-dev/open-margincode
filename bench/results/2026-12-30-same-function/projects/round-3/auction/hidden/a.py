import unittest
from datetime import datetime, timedelta

from auction.bidding import BidError, Lot, is_open, place_bid, winner

NOW = datetime(2025, 3, 1, 12, 0)


def lot(**kw):
    return Lot("clock", 1000, NOW + timedelta(hours=1), **kw)


class Tests(unittest.TestCase):
    def test_small_step(self):
        item = lot()
        place_bid(item, "ana", 2000, NOW)
        with self.assertRaises(BidError):
            place_bid(item, "bo", 2099, NOW)
        self.assertEqual(len(item.bids), 1)
        self.assertEqual(place_bid(item, "bo", 2100, NOW).amount, 2100)

    def test_large_step(self):
        item = lot()
        place_bid(item, "ana", 10000, NOW)
        with self.assertRaises(BidError):
            place_bid(item, "bo", 10499, NOW)
        place_bid(item, "bo", 10500, NOW)


if __name__ == "__main__":
    unittest.main()
