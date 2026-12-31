import unittest

from payroll.commission import Sale, monthly_commission, top_seller


class CommissionTest(unittest.TestCase):
    def test_base_rate(self):
        sales = [Sale("kim", 100000, "2025-03"), Sale("kim", 50000, "2025-04")]
        self.assertEqual(monthly_commission(sales, "kim", "2025-03"), 5000)

    def test_no_sales(self):
        self.assertEqual(monthly_commission([], "kim", "2025-03"), 0)
        self.assertIsNone(top_seller([], "2025-03"))
