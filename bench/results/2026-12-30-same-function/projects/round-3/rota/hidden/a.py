import unittest
from datetime import date, time
from rota.schedule import Shift, Volunteer, fill_rota


def shift(i, day, hour, skill=''):
    return Shift(i, date(2025, 3, day), time(hour), skill)


class Hidden(unittest.TestCase):
    def test_second_shift_same_day_left_empty(self):
        rota = fill_rota([shift("am", 4, 9), shift("pm", 4, 14)], [Volunteer("Ana", {1})])
        self.assertEqual(rota, {"am": "Ana", "pm": None})

    def test_other_person_takes_it(self):
        people = [Volunteer("Ana", {1}, {"van"}), Volunteer("Ben", {1})]
        rota = fill_rota([shift("am", 4, 9), shift("pm", 4, 14, "van")], people)
        self.assertEqual(rota, {"am": "Ana", "pm": None})

    def test_next_day_is_fine(self):
        rota = fill_rota([shift("t", 4, 9), shift("w", 5, 9)], [Volunteer("Ana", {1, 2})])
        self.assertEqual(rota, {"t": "Ana", "w": "Ana"})


if __name__ == '__main__':
    unittest.main()
