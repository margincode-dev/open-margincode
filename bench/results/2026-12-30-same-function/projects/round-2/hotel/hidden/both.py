import unittest
from datetime import date
from guesthouse.rates import Room, stay_price

MONDAY = date(2025, 3, 3)
ROOM = Room("Blue", 10005, weekend_extra=2000)


class Hidden(unittest.TestCase):
    def test_breakfast_not_discounted(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 7, breakfast_guests=2), 83432)

    def test_short_stay_with_breakfast(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 1, breakfast_guests=1), 11205)


if __name__ == '__main__':
    unittest.main()
