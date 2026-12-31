import unittest
from datetime import date

from warranty.claims import Claim, Product, assess_claim

WASHER = Product("Washer", 40000)


def claim(reported, parts=8000, labour=2001, fault="motor"):
    return Claim(date(2022, 1, 10), reported, fault, parts, labour)

class Hidden(unittest.TestCase):
    def test_goodwill_pays_about_half(self):
        d = assess_claim(claim(date(2024, 1, 10)), WASHER)
        self.assertEqual((d.approved, d.reason), (True, "goodwill"))
        self.assertIn(d.payout, (5000, 2500))

    def test_goodwill_ends(self):
        self.assertTrue(assess_claim(claim(date(2024, 4, 9)), WASHER).approved)
        self.assertFalse(assess_claim(claim(date(2024, 4, 10)), WASHER).approved)

    def test_exclusions_still_apply(self):
        self.assertFalse(assess_claim(claim(date(2024, 2, 1), fault="misuse"), WASHER).approved)


if __name__ == '__main__':
    unittest.main()
