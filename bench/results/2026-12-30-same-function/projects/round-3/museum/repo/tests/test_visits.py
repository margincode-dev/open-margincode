import unittest
from datetime import date, time

from museum.visits import Booking, book, free_slots


class VisitsTest(unittest.TestCase):
    def test_closed_on_mondays(self):
        self.assertEqual(free_slots(date(2025, 3, 3), []), [])

    def test_full_slot_is_not_listed(self):
        day = date(2025, 3, 4)
        taken = [Booking("school", day, time(10, 0), 30)]
        self.assertNotIn(time(10, 0), [s for s, _ in free_slots(day, taken)])

    def test_book(self):
        bookings = []
        book(bookings, "Ng", date(2025, 3, 4), time(13, 0), 4)
        self.assertEqual(len(bookings), 1)
