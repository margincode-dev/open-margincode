import unittest
from datetime import datetime
from tolls.charges import Trip, toll_charge


def trip(hour, vehicle="car", sections=("river",), **kw):
    return Trip("AB1", vehicle, datetime(2025, 5, 2, hour), sections, **kw)


class Hidden(unittest.TestCase):
    def test_night_discount(self):
        self.assertEqual(toll_charge(trip(23)), 54)
        self.assertEqual(toll_charge(trip(5, "van", ("airport",))), 114)

    def test_day_and_boundaries(self):
        self.assertEqual(toll_charge(trip(6)), 72)
        self.assertEqual(toll_charge(trip(22)), 54)
        self.assertEqual(toll_charge(trip(23, "fire")), 0)


if __name__ == '__main__':
    unittest.main()
