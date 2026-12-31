import unittest
from datetime import date

from lending.loans import Calendar, Item, Loan, fine_for


def loan(price=1500, kind="book"):
    # due on Wednesday 5 March 2025
    return Loan(Item("Emma", kind, price), "Sam", date(2025, 2, 12), date(2025, 3, 5))


class Hidden(unittest.TestCase):
    def test_sundays_not_counted(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 19), Calendar()), 240)

    def test_holiday_not_counted(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 13), Calendar(holidays={date(2025, 3, 10)})), 120)

    def test_only_closed_days(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 9), Calendar(holidays={date(2025, 3, 6), date(2025, 3, 7), date(2025, 3, 8)})), 0)

    def test_cap(self):
        self.assertEqual(fine_for(loan(price=100), date(2025, 3, 28), Calendar()), 100)

if __name__ == '__main__':
    unittest.main()
