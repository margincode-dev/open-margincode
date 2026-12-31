import unittest
from decimal import Decimal
from exchange.convert import UnknownRate, convert, load_rates

D = Decimal
RATES = load_rates([("GBP", "USD", "1.25"), ("USD", "JPY", "150.7"), ("GBP", "EUR", "1.20"),
                    ("USD", "EUR", "0.5")])


class Hidden(unittest.TestCase):
    def test_one_fee_through_dollars(self):
        self.assertEqual(convert(D("100"), "GBP", "JPY", RATES, fee_percent=D("2")), D("18460"))


if __name__ == '__main__':
    unittest.main()
