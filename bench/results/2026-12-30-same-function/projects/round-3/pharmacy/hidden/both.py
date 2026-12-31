import unittest
from datetime import date
from pharmacy.refills import Prescription, refill_date

TODAY = date(2025, 3, 10)


def rx():
    return Prescription("Ana", "statin", 30, 1, date(2025, 3, 3), 2)


class Hidden(unittest.TestCase):
    def test_day_before_trip_is_sunday(self):
        trip = (date(2025, 3, 24), date(2025, 4, 5))
        self.assertEqual(refill_date(rx(), TODAY, trip=trip), date(2025, 3, 22))

    def test_day_before_trip_is_holiday(self):
        trip = (date(2025, 3, 27), date(2025, 4, 5))
        got = refill_date(rx(), TODAY, holidays={date(2025, 3, 26)}, trip=trip)
        self.assertEqual(got, date(2025, 3, 25))


if __name__ == '__main__':
    unittest.main()
