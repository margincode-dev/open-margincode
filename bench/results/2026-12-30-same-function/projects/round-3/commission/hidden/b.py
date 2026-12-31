import unittest
from payroll.commission import Sale, monthly_commission


def earned(*amounts, returned=()):
    sales = [Sale('kim', a, '2025-03') for a in amounts]
    sales += [Sale('kim', a, '2025-03', True) for a in returned]
    return monthly_commission(sales, 'kim', '2025-03')


class Hidden(unittest.TestCase):
    def test_returns_left_out(self):
        self.assertEqual(earned(100000, returned=(40000,)), 5000)

    def test_all_returned(self):
        self.assertEqual(earned(returned=(40000,)), 0)


if __name__ == '__main__':
    unittest.main()
