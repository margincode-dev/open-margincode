import unittest

from orchestra.rehearsal import Piece, plan_rehearsal


def run(minutes, *lengths):
    pieces = [Piece(f"p{i}", n) for i, n in enumerate(lengths)]
    return [(s.start, s.title, s.minutes) for s in plan_rehearsal(pieces, minutes)]

class Hidden(unittest.TestCase):
    def test_shortened_after_break(self):
        self.assertEqual(run(100, 60, 40), [(0, "p0", 60), (60, "Break", 15), (75, "p1", 25)])

    def test_not_cut_to_avoid_break(self):
        self.assertEqual(run(90, 70, 30), [(0, "p0", 70)])


if __name__ == '__main__':
    unittest.main()
