import unittest
from datetime import datetime, timedelta

from parking.fees import parking_fee


START = datetime(2025, 5, 1, 8, 0)


def fee(minutes, *args, **kwargs):
    return parking_fee(START, START + timedelta(minutes=minutes), *args, **kwargs)


class Hidden(unittest.TestCase):
    def test_cap_on_what_is_left(self):
        self.assertEqual(fee(24 * 60 + 90, validated_minutes=120), 1500)

    def test_under_cap(self):
        self.assertEqual(fee(600, validated_minutes=480), 400)

if __name__ == '__main__':
    unittest.main()
