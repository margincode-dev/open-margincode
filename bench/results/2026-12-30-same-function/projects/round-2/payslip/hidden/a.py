import unittest
from payroll.payslip import Employee, build_payslip


class Hidden(unittest.TestCase):
    def test_overtime(self):
        slip = build_payslip(Employee("Sam", 1000), 45)
        self.assertEqual((slip.gross, slip.tax, slip.net), (47500, 4680, 42820))

    def test_no_overtime_at_40(self):
        self.assertEqual(build_payslip(Employee("Sam", 1000), 40).gross, 40000)


if __name__ == '__main__':
    unittest.main()
