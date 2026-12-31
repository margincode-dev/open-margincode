import unittest
from datetime import datetime
from tolls.charges import Trip, toll_charge


def trip(hour, vehicle="car", sections=("river",), **kw):
    return Trip("AB1", vehicle, datetime(2025, 5, 2, hour), sections, **kw)


class Hidden(unittest.TestCase):
    def test_fee_is_not_discounted(self):
        self.assertEqual(toll_charge(trip(23, tag=False)), 234)


if __name__ == '__main__':
    unittest.main()
