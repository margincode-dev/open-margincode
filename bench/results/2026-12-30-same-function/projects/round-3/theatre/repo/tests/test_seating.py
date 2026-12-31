import unittest

from boxoffice.seating import House, best_seats, book, seats_left


class SeatingTest(unittest.TestCase):
    def test_centre_of_front_row(self):
        self.assertEqual(best_seats(House([("A", "......")]), 2), ("A", 3))

    def test_booking(self):
        house = House([("A", "....")])
        book(house, "A", 1, 2)
        self.assertEqual(seats_left(house), 2)
