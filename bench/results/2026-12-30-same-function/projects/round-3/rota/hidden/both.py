import unittest
from datetime import date, time
from rota.schedule import Shift, Volunteer, fill_rota


def shift(i, day, hour, skill=''):
    return Shift(i, date(2025, 3, day), time(hour), skill)


class Hidden(unittest.TestCase):
    def test_both_limits(self):
        shifts = [shift("a", 4, 9), shift("b", 4, 14), shift("c", 5, 9), shift("d", 6, 9)]
        rota = fill_rota(shifts, [Volunteer("Ana", {1, 2, 3})], max_shifts=2)
        self.assertEqual(rota, {"a": "Ana", "b": None, "c": "Ana", "d": None})


if __name__ == '__main__':
    unittest.main()
