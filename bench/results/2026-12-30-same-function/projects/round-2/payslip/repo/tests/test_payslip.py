import unittest

from payroll.payslip import Employee, build_payslip, format_pence


class PayslipTest(unittest.TestCase):
    def test_plain_week(self):
        slip = build_payslip(Employee("Sam", 1000), 30)
        self.assertEqual((slip.gross, slip.tax, slip.net), (30000, 1180, 28820))

    def test_negative_hours(self):
        with self.assertRaises(ValueError):
            build_payslip(Employee("Sam", 1000), -1)

    def test_format(self):
        self.assertEqual(format_pence(1205), "12.05")
