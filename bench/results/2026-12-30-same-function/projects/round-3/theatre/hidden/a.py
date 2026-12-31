import unittest
from boxoffice.seating import House, best_seats


class Hidden(unittest.TestCase):
    def test_skips_rows_with_stairs(self):
        house = House([("A", "......"), ("B", "......")], frozenset({"B"}))
        self.assertEqual(best_seats(house, 2, step_free=True), ("B", 3))
        self.assertEqual(best_seats(house, 2)[0], "A")

    def test_nothing_step_free(self):
        house = House([("A", "......"), ("B", "xxxxxx")], frozenset({"B"}))
        self.assertIsNone(best_seats(house, 2, step_free=True))


if __name__ == '__main__':
    unittest.main()
