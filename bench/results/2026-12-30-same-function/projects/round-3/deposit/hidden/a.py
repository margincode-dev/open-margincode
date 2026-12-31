import unittest
from datetime import date, timedelta
from decimal import Decimal
from savings.interest import Account, interest_earned

START, END = date(2025, 1, 1), date(2026, 1, 1)


def account(**kw):
    return Account("Kim", Decimal("0.02"), movements=[(START, 200000)], **kw)


class Hidden(unittest.TestCase):
    def test_bonus_on_part_above(self):
        acc = account(bonus_threshold=100000, bonus_rate=Decimal("0.01"))
        self.assertEqual(interest_earned(acc, START, END), 5000)

    def test_zero_threshold_means_none(self):
        acc = account(bonus_rate=Decimal("0.01"))
        self.assertEqual(interest_earned(acc, START, END), 4000)


if __name__ == '__main__':
    unittest.main()
