import unittest
from decimal import Decimal

from exchange.convert import UnknownRate, convert, load_rates

RATES = load_rates([("GBP", "EUR", "1.20")])


class ConvertTest(unittest.TestCase):
    def test_direct_rate(self):
        self.assertEqual(convert(Decimal("10"), "GBP", "EUR", RATES), Decimal("12.00"))

    def test_missing_rate(self):
        with self.assertRaises(UnknownRate):
            convert(Decimal("10"), "EUR", "JPY", RATES)
