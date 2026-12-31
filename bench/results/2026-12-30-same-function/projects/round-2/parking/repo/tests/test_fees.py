import unittest
from datetime import datetime, timedelta

from parking.fees import parking_fee, ticket


START = datetime(2025, 5, 1, 8, 0)


def fee(minutes, *args, **kwargs):
    return parking_fee(START, START + timedelta(minutes=minutes), *args, **kwargs)


class FeeTest(unittest.TestCase):
    def test_started_hours(self):
        self.assertEqual(fee(61), 400)

    def test_grace(self):
        self.assertEqual(fee(10), 0)

    def test_ticket(self):
        self.assertIn('Plate: AB1', ticket('ab1', START, START))


if __name__ == '__main__':
    unittest.main()
