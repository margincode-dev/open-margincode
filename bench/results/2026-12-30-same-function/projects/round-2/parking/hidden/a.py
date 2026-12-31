import unittest
from datetime import datetime, timedelta

from parking.fees import parking_fee


START = datetime(2025, 5, 1, 8, 0)


def fee(minutes, *args, **kwargs):
    return parking_fee(START, START + timedelta(minutes=minutes), *args, **kwargs)


class Hidden(unittest.TestCase):
    def test_capped(self):
        self.assertEqual(fee(600), 1500)

    def test_two_days(self):
        self.assertEqual(fee(24 * 60 + 90), 1900)

    def test_bike(self):
        self.assertEqual(fee(600, 'motorbike'), 600)

if __name__ == '__main__':
    unittest.main()
