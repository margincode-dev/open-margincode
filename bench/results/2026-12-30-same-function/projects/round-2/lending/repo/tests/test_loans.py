import unittest
from datetime import date

from lending.loans import Calendar, Item, Loan, fine_for, format_pence


def loan(price=1500, kind="book"):
    # due on Wednesday 5 March 2025
    return Loan(Item("Emma", kind, price), "Sam", date(2025, 2, 12), date(2025, 3, 5))


class LoanTest(unittest.TestCase):
    def test_on_time(self):
        self.assertEqual(fine_for(loan(), date(2025, 3, 5), Calendar()), 0)

    def test_format(self):
        self.assertEqual(format_pence(205), '2.05')


if __name__ == '__main__':
    unittest.main()
