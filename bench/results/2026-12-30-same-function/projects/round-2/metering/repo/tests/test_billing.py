import unittest
from datetime import date
from decimal import Decimal

from metering.billing import Reading, Tariff, bill

TARIFF = Tariff(Decimal("0.25"), Decimal("0.50"))


class BillTest(unittest.TestCase):
    def test_simple_bill(self):
        result = bill([Reading(date(2025, 1, 1), 100), Reading(date(2025, 1, 11), 140)], TARIFF)
        self.assertEqual(result, {"days": 10, "units": 40, "total": Decimal("15.00")})

    def test_one_reading_is_refused(self):
        with self.assertRaises(ValueError):
            bill([Reading(date(2025, 1, 1), 100)], TARIFF)
