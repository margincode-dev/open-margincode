import unittest
from bakery.oven import Batch, plan_oven


def times(batches):
    return [(s.begin, s.end) for s in plan_oven(batches, 300)]


class Hidden(unittest.TestCase):
    def test_change_costs_time(self):
        got = times([Batch("a", 30, 230), Batch("b", 20, 180), Batch("c", 10, 180)])
        self.assertEqual(got, [(300, 330), (340, 360), (360, 370)])


if __name__ == '__main__':
    unittest.main()
