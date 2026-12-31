import unittest
from lift.planner import DOWN, UP, plan_stops


class Hidden(unittest.TestCase):
    def test_closed_priority_not_served(self):
        self.assertEqual(plan_stops(3, UP, [1, 5], closed={9}, priority=9), [5, 1])

    def test_open_priority_with_closed_floor(self):
        self.assertEqual(plan_stops(3, UP, [1, 5, 8], closed={5}, priority=1), [1, 8])


if __name__ == '__main__':
    unittest.main()
