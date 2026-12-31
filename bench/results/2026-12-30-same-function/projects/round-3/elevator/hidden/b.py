import unittest
from lift.planner import DOWN, UP, plan_stops


class Hidden(unittest.TestCase):
    def test_priority_first(self):
        self.assertEqual(plan_stops(3, UP, [1, 5, 8], priority=1), [1, 5, 8])
        self.assertEqual(plan_stops(3, UP, [5, 8], priority=0), [0, 5, 8])

    def test_priority_at_current_floor(self):
        self.assertEqual(plan_stops(3, UP, [5], priority=3), [5])


if __name__ == '__main__':
    unittest.main()
