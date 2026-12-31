import unittest
from datetime import date

from warranty.claims import Claim, Product, assess_claim, months_between


class ClaimTest(unittest.TestCase):
    def test_excluded_fault(self):
        claim = Claim(date(2024, 1, 10), date(2024, 3, 1), "misuse", 5000, 2000)
        self.assertFalse(assess_claim(claim, Product("Kettle", 4000)).approved)

    def test_months(self):
        self.assertEqual(months_between(date(2024, 1, 10), date(2024, 3, 9)), 1)
