import unittest

from lift.planner import DOWN, UP, display, plan_stops, trip_seconds


class PlannerTest(unittest.TestCase):
    def test_keeps_direction(self):
        self.assertEqual(plan_stops(3, UP, [1, 5, 3, 8]), [5, 8, 1])
        self.assertEqual(plan_stops(3, DOWN, [1, 5, 8]), [1, 5, 8])

    def test_timing_and_display(self):
        self.assertEqual(trip_seconds(0, [2]), 14)
        self.assertEqual(display(0, [-1, 2]), "G: B1 2")
