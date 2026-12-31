import unittest
from datetime import datetime, timedelta

from parking.fees import parking_fee


START = datetime(2025, 5, 1, 8, 0)


def fee(minutes, *args, **kwargs):
    return parking_fee(START, START + timedelta(minutes=minutes), *args, **kwargs)


class Hidden(unittest.TestCase):
    def test_validated(self):
        self.assertEqual(fee(150, validated_minutes=60), 400)

    def test_all_validated(self):
        self.assertEqual(fee(45, validated_minutes=60), 0)

    def test_rest_after_validation(self):
        self.assertEqual(fee(65, validated_minutes=60), 200)

if __name__ == '__main__':
    unittest.main()
