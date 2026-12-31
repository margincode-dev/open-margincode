import unittest
from datetime import date, time
from museum.visits import Booking, free_slots


class Hidden(unittest.TestCase):
    def test_exact_fit_and_too_big(self):
        day = date(2025, 3, 4)
        taken = [Booking("x", day, time(10, 0), 24)]
        self.assertIn((time(10, 0), 6), free_slots(day, taken, party_size=6))
        self.assertNotIn(time(10, 0), [s for s, _ in free_slots(day, taken, party_size=7)])

    def test_default_party(self):
        self.assertEqual(len(free_slots(date(2025, 3, 4), [])), 5)


if __name__ == '__main__':
    unittest.main()
