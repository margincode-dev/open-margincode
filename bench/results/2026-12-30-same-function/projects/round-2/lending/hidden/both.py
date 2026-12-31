import unittest
from datetime import date

from lending.loans import Calendar, Item, Loan, fine_for


def loan(price=1500, kind="book"):
    # due on Wednesday 5 March 2025
    return Loan(Item("Emma", kind, price), "Sam", date(2025, 2, 12), date(2025, 3, 5))


class Hidden(unittest.TestCase):
    def test_grace_in_open_days(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 10), Calendar(holidays={date(2025, 3, 10)})), 0)

    def test_sunday_not_in_grace(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 9), Calendar()), 0)

    def test_charged_for_open_days(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 11), Calendar()), 100)

if __name__ == '__main__':
    unittest.main()
