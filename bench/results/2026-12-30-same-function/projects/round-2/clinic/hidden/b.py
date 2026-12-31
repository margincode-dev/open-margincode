import unittest
from clinic.slots import Span, free_slots


class Hidden(unittest.TestCase):
    def test_after_booking(self):
        out = free_slots(Span(540, 660), [Span(570, 600)], 30, turnaround=10)
        self.assertEqual(out, [540, 630])

    def test_exact_gap(self):
        out = free_slots(Span(540, 660), [Span(540, 560)], 30, turnaround=10)
        self.assertEqual(out, [570, 600, 630])


if __name__ == '__main__':
    unittest.main()
