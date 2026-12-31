import unittest
from datetime import date, time
from museum.visits import Booking, free_slots


class Hidden(unittest.TestCase):
    def test_party_cannot_use_walk_in_places(self):
        day = date(2025, 3, 8)
        self.assertEqual(free_slots(day, [], party_size=26), [])
        self.assertEqual(len(free_slots(day, [], party_size=25)), 5)


if __name__ == '__main__':
    unittest.main()
