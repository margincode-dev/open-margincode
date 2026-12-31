import unittest
from decimal import Decimal
from exchange.convert import UnknownRate, convert, load_rates

D = Decimal
RATES = load_rates([("GBP", "USD", "1.25"), ("USD", "JPY", "150.7"), ("GBP", "EUR", "1.20"),
                    ("USD", "EUR", "0.5")])


class Hidden(unittest.TestCase):
    def test_through_dollars(self):
        self.assertEqual(convert(D("10.01"), "GBP", "JPY", RATES), D("1885"))

    def test_direct_preferred(self):
        self.assertEqual(convert(D("10"), "GBP", "EUR", RATES), D("12.00"))

    def test_no_route(self):
        with self.assertRaises(UnknownRate):
            convert(D("10"), "EUR", "JPY", RATES)


if __name__ == '__main__':
    unittest.main()
