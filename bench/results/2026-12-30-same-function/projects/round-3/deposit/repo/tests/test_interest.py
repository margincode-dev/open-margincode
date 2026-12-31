import unittest
from datetime import date
from decimal import Decimal

from savings.interest import Account, deposit, interest_earned, withdraw


class InterestTest(unittest.TestCase):
    def test_a_year_at_two_percent(self):
        account = Account("Kim", Decimal("0.02"))
        deposit(account, date(2025, 1, 1), 100000)
        self.assertEqual(interest_earned(account, date(2025, 1, 1), date(2026, 1, 1)), 2000)

    def test_no_overdraft(self):
        with self.assertRaises(ValueError):
            withdraw(Account("Kim", Decimal("0.02")), date(2025, 1, 1), 1)
