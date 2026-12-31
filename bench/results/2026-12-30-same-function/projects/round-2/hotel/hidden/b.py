import unittest
from datetime import date
from guesthouse.rates import Room, stay_price

MONDAY = date(2025, 3, 3)
ROOM = Room("Blue", 10005, weekend_extra=2000)


class Hidden(unittest.TestCase):
    def test_breakfast_added(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 2, breakfast_guests=2), 24810)

    def test_default_none(self):
        self.assertEqual(stay_price(ROOM, MONDAY, 2), 20010)


if __name__ == '__main__':
    unittest.main()
