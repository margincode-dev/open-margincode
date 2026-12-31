import unittest
from boxoffice.seating import House, best_seats


class Hidden(unittest.TestCase):
    def test_tidy_row_must_be_step_free(self):
        house = House([("A", "...."), ("B", "...")], frozenset({"B"}))
        self.assertEqual(best_seats(house, 2, step_free=True), ("B", 1))

    def test_tidy_among_step_free(self):
        house = House([("A", "...."), ("B", "..."), ("C", "....")], frozenset({"B", "C"}))
        self.assertEqual(best_seats(house, 2, step_free=True), ("C", 1))


if __name__ == '__main__':
    unittest.main()
