import unittest
from datetime import datetime
from harbour.tides import safe_windows


def at(hour, minute=0):
    return datetime(2025, 3, 4, hour, minute)


# Deep from 04:00 to 06:00 and from 09:00 to 09:30.
SAMPLES = [(at(3), 100), (at(4), 300), (at(5), 320), (at(6), 300), (at(7), 100),
           (at(9), 300), (at(9, 30), 300), (at(10), 100)]


class Hidden(unittest.TestCase):
    def test_length_measured_after_daylight_cut(self):
        self.assertEqual(safe_windows(SAMPLES, 200, min_minutes=45, daylight=(at(5, 30), at(18))),
                         [])

    def test_long_enough_after_cut(self):
        self.assertEqual(safe_windows(SAMPLES, 200, min_minutes=30, daylight=(at(5, 30), at(18))),
                         [(at(5, 30), at(6)), (at(9), at(9, 30))])


if __name__ == '__main__':
    unittest.main()
