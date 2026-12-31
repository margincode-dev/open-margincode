import unittest
from datetime import datetime
from tolls.charges import Trip, toll_charge


def trip(hour, vehicle="car", sections=("river",), **kw):
    return Trip("AB1", vehicle, datetime(2025, 5, 2, hour), sections, **kw)


class Hidden(unittest.TestCase):
    def test_video_fee(self):
        self.assertEqual(toll_charge(trip(12, tag=False)), 252)
        self.assertEqual(toll_charge(trip(12)), 72)
        self.assertEqual(toll_charge(trip(12, "ambulance", tag=False)), 0)


if __name__ == '__main__':
    unittest.main()
