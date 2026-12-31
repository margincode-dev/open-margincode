import unittest
from payroll.commission import Sale, monthly_commission


def earned(*amounts, returned=()):
    sales = [Sale('kim', a, '2025-03') for a in amounts]
    sales += [Sale('kim', a, '2025-03', True) for a in returned]
    return monthly_commission(sales, 'kim', '2025-03')


class Hidden(unittest.TestCase):
    def test_returns_do_not_reach_target(self):
        self.assertEqual(earned(1900000, returned=(500000,)), 95000)

    def test_accelerator_on_kept_sales(self):
        self.assertEqual(earned(2500000, returned=(500000,)), 140000)


if __name__ == '__main__':
    unittest.main()
