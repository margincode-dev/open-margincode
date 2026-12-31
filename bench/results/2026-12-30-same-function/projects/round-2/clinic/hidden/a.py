import unittest
from clinic.slots import Span, free_slots


class Hidden(unittest.TestCase):
    def test_break_blocks(self):
        out = free_slots(Span(540, 660), [], 30, breaks=[Span(580, 610)])
        self.assertEqual(out, [540, 630])

    def test_back_to_back_with_break(self):
        out = free_slots(Span(540, 630), [Span(540, 570)], 30, breaks=[Span(600, 630)])
        self.assertEqual(out, [570])


if __name__ == '__main__':
    unittest.main()
