import unittest
from datetime import date, timedelta
from decimal import Decimal
from savings.interest import Account, interest_earned

START, END = date(2025, 1, 1), date(2026, 1, 1)


def account(**kw):
    return Account("Kim", Decimal("0.02"), movements=[(START, 200000)], **kw)


class Hidden(unittest.TestCase):
    def test_change_part_way(self):
        acc = account(rate_changes=[(date(2025, 1, 1) + timedelta(days=73), Decimal("0.03"))])
        self.assertEqual(interest_earned(acc, START, END), 5600)

    def test_unordered_changes_and_earlier_start(self):
        acc = account(rate_changes=[(date(2025, 1, 1), Decimal("0.05")), (date(2024, 6, 1), Decimal("0.01"))])
        self.assertEqual(interest_earned(acc, START, END), 10000)


if __name__ == '__main__':
    unittest.main()
