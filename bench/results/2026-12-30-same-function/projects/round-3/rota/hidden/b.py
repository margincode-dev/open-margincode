import unittest
from datetime import date, time
from rota.schedule import Shift, Volunteer, fill_rota


def shift(i, day, hour, skill=''):
    return Shift(i, date(2025, 3, day), time(hour), skill)


class Hidden(unittest.TestCase):
    def test_cap(self):
        shifts = [shift("t", 4, 9), shift("w", 5, 9), shift("h", 6, 9)]
        rota = fill_rota(shifts, [Volunteer("Ana", {1, 2, 3})], max_shifts=2)
        self.assertEqual(rota, {"t": "Ana", "w": "Ana", "h": None})

    def test_no_cap_by_default(self):
        shifts = [shift("t", 4, 9), shift("w", 5, 9), shift("h", 6, 9)]
        rota = fill_rota(shifts, [Volunteer("Ana", {1, 2, 3})])
        self.assertEqual(list(rota.values()), ["Ana"] * 3)


if __name__ == '__main__':
    unittest.main()
