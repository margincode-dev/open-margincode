import unittest
from boxoffice.seating import House, best_seats


class Hidden(unittest.TestCase):
    def test_avoids_lone_seat(self):
        self.assertEqual(best_seats(House([("A", ".....")]), 2), ("A", 1))

    def test_later_row_preferred(self):
        house = House([("A", "..."), ("B", "....")])
        self.assertEqual(best_seats(house, 2), ("B", 1))

    def test_falls_back(self):
        self.assertEqual(best_seats(House([("A", "...")]), 2), ("A", 1))


if __name__ == '__main__':
    unittest.main()
