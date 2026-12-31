import unittest
from decimal import Decimal
from exchange.convert import UnknownRate, convert, load_rates

D = Decimal
RATES = load_rates([("GBP", "USD", "1.25"), ("USD", "JPY", "150.7"), ("GBP", "EUR", "1.20"),
                    ("USD", "EUR", "0.5")])


class Hidden(unittest.TestCase):
    def test_fee(self):
        self.assertEqual(convert(D("100"), "GBP", "EUR", RATES, fee_percent=D("2")), D("117.60"))

    def test_fee_not_rounded(self):
        self.assertEqual(convert(D("0.99"), "GBP", "EUR", RATES, fee_percent=D("1")), D("1.17"))

    def test_same_currency_free(self):
        self.assertEqual(convert(D("5"), "GBP", "GBP", RATES, fee_percent=D("10")), D("5.00"))


if __name__ == '__main__':
    unittest.main()
