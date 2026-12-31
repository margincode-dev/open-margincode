import unittest
from datetime import date

from warranty.claims import Claim, Product, assess_claim

WASHER = Product("Washer", 40000)


def claim(reported, parts=8000, labour=2001, fault="motor"):
    return Claim(date(2022, 1, 10), reported, fault, parts, labour)

class Hidden(unittest.TestCase):
    def test_excess_taken_off(self):
        self.assertEqual(assess_claim(claim(date(2023, 1, 1)), WASHER).payout, 7501)

    def test_after_cap(self):
        self.assertEqual(assess_claim(claim(date(2023, 1, 1), parts=50000), WASHER).payout, 37500)

    def test_not_negative(self):
        d = assess_claim(claim(date(2023, 1, 1), 1000, 0), WASHER)
        self.assertEqual((d.approved, d.payout, d.reason), (True, 0, "approved"))


if __name__ == '__main__':
    unittest.main()
