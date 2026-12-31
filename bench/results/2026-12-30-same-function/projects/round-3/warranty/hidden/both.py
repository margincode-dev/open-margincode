import unittest
from datetime import date

from warranty.claims import Claim, Product, assess_claim

WASHER = Product("Washer", 40000)


def claim(reported, parts=8000, labour=2001, fault="motor"):
    return Claim(date(2022, 1, 10), reported, fault, parts, labour)

class Hidden(unittest.TestCase):
    def test_half_then_excess(self):
        d = assess_claim(claim(date(2024, 2, 1)), WASHER)
        self.assertEqual((d.payout, d.reason), (2500, "goodwill"))


if __name__ == '__main__':
    unittest.main()
