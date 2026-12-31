import unittest
from datetime import date
from guesthouse.rates import Room, stay_price

MONDAY = date(2025, 3, 3)
ROOM = Room("Blue", 10005, weekend_extra=2000)


class Hidden(unittest.TestCase):
    def test_week_discounted(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 7), 66632)

    def test_six_nights_full(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 6), 64030)


if __name__ == '__main__':
    unittest.main()
