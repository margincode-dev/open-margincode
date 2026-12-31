import unittest
from datetime import date, time
from museum.visits import Booking, free_slots


class Hidden(unittest.TestCase):
    def test_weekend_holds_five(self):
        for day in (date(2025, 3, 8), date(2025, 3, 9)):
            self.assertEqual(free_slots(day, [])[0], (time(10, 0), 25))

    def test_weekend_slot_with_only_held_places(self):
        day = date(2025, 3, 8)
        taken = [Booking("x", day, time(10, 0), 25)]
        self.assertNotIn(time(10, 0), [s for s, _ in free_slots(day, taken)])

    def test_weekday_unchanged(self):
        self.assertEqual(free_slots(date(2025, 3, 7), [])[0], (time(10, 0), 30))


if __name__ == '__main__':
    unittest.main()
