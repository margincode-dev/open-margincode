import unittest
from datetime import date
from pharmacy.refills import Prescription, refill_date

TODAY = date(2025, 3, 10)


def rx():
    return Prescription("Ana", "statin", 30, 1, date(2025, 3, 3), 2)


class Hidden(unittest.TestCase):
    def test_sunday_moves_back(self):
        # 2025-03-30 is a Sunday
        self.assertEqual(refill_date(rx(), TODAY, holidays=()), date(2025, 3, 29))

    def test_holiday_and_sunday(self):
        self.assertEqual(refill_date(rx(), TODAY, holidays={date(2025, 3, 29)}), date(2025, 3, 28))

    def test_forward_when_earlier_is_past(self):
        self.assertEqual(refill_date(rx(), date(2025, 3, 30), holidays={date(2025, 3, 31)}), date(2025, 4, 1))


if __name__ == '__main__':
    unittest.main()
