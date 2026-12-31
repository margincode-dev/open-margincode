import unittest
from payroll.payslip import Employee, build_payslip


class Hidden(unittest.TestCase):
    def test_pension_before_tax(self):
        slip = build_payslip(Employee("Sam", 1000, 5), 30)
        self.assertEqual((slip.pension, slip.tax, slip.net), (1500, 880, 27620))

    def test_part_pence_dropped(self):
        self.assertEqual(build_payslip(Employee("Sam", 999, 3), 30).pension, 899)


if __name__ == '__main__':
    unittest.main()
