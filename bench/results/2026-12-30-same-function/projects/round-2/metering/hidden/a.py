import unittest
from datetime import date
from decimal import Decimal
from metering.billing import Reading, Tariff, bill

D = Decimal


def reads(*values):
    return [Reading(date(2025, 1, 1 + 10 * i), v) for i, v in enumerate(values)]


class Hidden(unittest.TestCase):
    def test_rollover(self):
        r = bill(reads(990, 9), Tariff(D("1"), D("0")), register_max=999)
        self.assertEqual((r["units"], r["total"]), (19, D("19.00")))

    def test_without_max_refused(self):
        with self.assertRaises(ValueError):
            bill(reads(990, 9), Tariff(D("1"), D("0")))


if __name__ == '__main__':
    unittest.main()
