import unittest
from clinic.slots import Span, free_slots


class Hidden(unittest.TestCase):
    def test_no_turnaround_after_break(self):
        out = free_slots(Span(540, 690), [Span(630, 660)], 30,
                         breaks=[Span(570, 600)], turnaround=10)
        self.assertEqual(out, [540, 600])


if __name__ == '__main__':
    unittest.main()
