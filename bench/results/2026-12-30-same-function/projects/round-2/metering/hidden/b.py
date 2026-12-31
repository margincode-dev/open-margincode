import unittest
from datetime import date
from decimal import Decimal
from metering.billing import Reading, Tariff, bill

D = Decimal


def reads(*values):
    return [Reading(date(2025, 1, 1 + 10 * i), v) for i, v in enumerate(values)]


class Hidden(unittest.TestCase):
    def test_two_steps(self):
        t = Tariff(D("0.30"), D("0.10"), threshold=50, second_rate=D("0.20"))
        r = bill(reads(0, 40, 80), t)
        self.assertEqual((r["units"], r["total"]), (80, D("23.00")))

    def test_under_threshold(self):
        t = Tariff(D("0.30"), D("0"), threshold=50, second_rate=D("0.20"))
        self.assertEqual(bill(reads(0, 40), t)["total"], D("12.00"))


if __name__ == '__main__':
    unittest.main()
