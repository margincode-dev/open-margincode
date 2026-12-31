import unittest

from clinic.slots import Span, day_sheet, free_slots, parse_time


class SlotsTest(unittest.TestCase):
    def test_booked_slot_skipped(self):
        self.assertEqual(free_slots(Span(540, 630), [Span(570, 600)], 30), [540, 600])

    def test_full(self):
        self.assertEqual(day_sheet(Span(540, 570), [Span(540, 570)], 30),
                         "No free appointments")

    def test_parse(self):
        self.assertEqual(parse_time("09:30"), 570)
