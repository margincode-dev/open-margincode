import unittest
from datetime import date
from decimal import Decimal
from metering.billing import Reading, Tariff, bill

D = Decimal


def reads(*values):
    return [Reading(date(2025, 1, 1 + 10 * i), v) for i, v in enumerate(values)]


class Hidden(unittest.TestCase):
    def test_rolled_units_are_stepped(self):
        t = Tariff(D("1"), D("0"), threshold=15, second_rate=D("0.50"))
        r = bill(reads(980, 990, 9), t, register_max=999)
        self.assertEqual((r["units"], r["total"]), (29, D("22.00")))


if __name__ == '__main__':
    unittest.main()
