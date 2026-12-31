import unittest
from payroll.commission import Sale, monthly_commission


def earned(*amounts, returned=()):
    sales = [Sale('kim', a, '2025-03') for a in amounts]
    sales += [Sale('kim', a, '2025-03', True) for a in returned]
    return monthly_commission(sales, 'kim', '2025-03')


class Hidden(unittest.TestCase):
    def test_above_target(self):
        self.assertEqual(earned(1500000, 1000000), 140000)

    def test_at_target(self):
        self.assertEqual(earned(2000000), 100000)


if __name__ == '__main__':
    unittest.main()
