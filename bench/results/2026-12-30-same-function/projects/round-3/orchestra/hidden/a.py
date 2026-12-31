import unittest

from orchestra.rehearsal import Piece, plan_rehearsal


def run(minutes, *lengths):
    pieces = [Piece(f"p{i}", n) for i, n in enumerate(lengths)]
    return [(s.start, s.title, s.minutes) for s in plan_rehearsal(pieces, minutes)]

class Hidden(unittest.TestCase):
    def test_break_before_long_stretch(self):
        self.assertEqual(run(150, 45, 40), [(0, "p0", 45), (45, "Break", 15), (60, "p1", 40)])

    def test_exactly_75_needs_no_break(self):
        self.assertEqual(run(75, 45, 30), [(0, "p0", 45), (45, "p1", 30)])

    def test_no_trailing_break(self):
        self.assertEqual(run(80, 70, 20, 5), [(0, "p0", 70), (70, "p2", 5)])


if __name__ == '__main__':
    unittest.main()
