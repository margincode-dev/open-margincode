import unittest
from lift.planner import DOWN, UP, plan_stops


class Hidden(unittest.TestCase):
    def test_closed_skipped(self):
        self.assertEqual(plan_stops(3, UP, [1, 5, 8], closed={5}), [8, 1])
        self.assertEqual(plan_stops(3, DOWN, [1, 5], closed=[1, 5]), [])


if __name__ == '__main__':
    unittest.main()
