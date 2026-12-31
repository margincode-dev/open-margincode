import unittest
from datetime import date

from guesthouse.rates import Room, fits, stay_price


class StayPriceTest(unittest.TestCase):
    def test_weekend_extra(self):
        room = Room("Blue", 9000, weekend_extra=1000)
        self.assertEqual(stay_price(room, date(2025, 3, 6), 2), 19000)

    def test_fits(self):
        self.assertTrue(fits(Room("Blue", 9000), 2))
        self.assertFalse(fits(Room("Blue", 9000), 3))
