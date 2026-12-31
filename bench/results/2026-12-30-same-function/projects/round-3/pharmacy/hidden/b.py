import unittest
from datetime import date
from pharmacy.refills import Prescription, refill_date

TODAY = date(2025, 3, 10)


def rx():
    return Prescription("Ana", "statin", 30, 1, date(2025, 3, 3), 2)


class Hidden(unittest.TestCase):
    def test_collect_before_leaving(self):
        trip = (date(2025, 3, 26), date(2025, 4, 5))
        self.assertEqual(refill_date(rx(), TODAY, trip=trip), date(2025, 3, 25))

    def test_trip_elsewhere_changes_nothing(self):
        trip = (date(2025, 4, 2), date(2025, 4, 5))
        self.assertIn(refill_date(rx(), TODAY, trip=trip), (date(2025, 3, 30), date(2025, 3, 29)))

    def test_not_before_today(self):
        trip = (date(2025, 3, 25), date(2025, 4, 5))
        self.assertEqual(refill_date(rx(), date(2025, 3, 25), trip=trip), date(2025, 3, 25))


if __name__ == '__main__':
    unittest.main()
