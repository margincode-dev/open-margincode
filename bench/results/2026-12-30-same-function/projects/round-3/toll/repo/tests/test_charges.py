import unittest
from datetime import datetime

from tolls.charges import Trip, receipt, toll_charge


class ChargeTest(unittest.TestCase):
    def test_by_distance(self):
        t = Trip("AB1", "car", datetime(2025, 5, 2, 12), ("north", "river"))
        self.assertEqual(toll_charge(t), 240)
        self.assertEqual(receipt(t), "AB1 02.05 12:00 20 km 2.40 EUR")

    def test_exempt(self):
        t = Trip("F1", "fire", datetime(2025, 5, 2, 12), ("north",))
        self.assertEqual(toll_charge(t), 0)
