import unittest
from payroll.payslip import Employee, build_payslip


class Hidden(unittest.TestCase):
    def test_pension_ignores_overtime(self):
        slip = build_payslip(Employee("Sam", 1000, 5), 45)
        self.assertEqual((slip.gross, slip.pension), (47500, 2000))
        self.assertEqual((slip.tax, slip.net), (4280, 41220))


if __name__ == '__main__':
    unittest.main()
