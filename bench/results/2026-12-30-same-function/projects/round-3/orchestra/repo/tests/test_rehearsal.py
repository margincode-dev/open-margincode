import unittest

from orchestra.rehearsal import Piece, clock_time, plan_rehearsal


class PlanTest(unittest.TestCase):
    def test_pieces_in_order(self):
        plan = plan_rehearsal([Piece("Overture", 20), Piece("Suite", 30)], 120)
        self.assertEqual([(s.start, s.title) for s in plan], [(0, "Overture"), (20, "Suite")])

    def test_clock_time(self):
        self.assertEqual(clock_time(19, 75), "20:15")
