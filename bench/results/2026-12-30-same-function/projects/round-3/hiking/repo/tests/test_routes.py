import unittest

from hiking.routes import Leg, Route, as_clock, estimate_minutes


class EstimateTest(unittest.TestCase):
    def test_short_flat_route(self):
        self.assertEqual(estimate_minutes(Route("Canal", [Leg("towpath", 3)])), 40)

    def test_clock(self):
        self.assertEqual(as_clock(125), "2h 05m")
