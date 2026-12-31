import unittest

from orchestra.rehearsal import Piece, plan_rehearsal


def run(minutes, *lengths):
    pieces = [Piece(f"p{i}", n) for i, n in enumerate(lengths)]
    return [(s.start, s.title, s.minutes) for s in plan_rehearsal(pieces, minutes)]

class Hidden(unittest.TestCase):
    def test_last_piece_shortened(self):
        self.assertEqual(run(60, 40, 30), [(0, "p0", 40), (40, "p1", 20)])

    def test_too_little_left(self):
        self.assertEqual(run(48, 40, 30, 5), [(0, "p0", 40), (40, "p2", 5)])


if __name__ == '__main__':
    unittest.main()
