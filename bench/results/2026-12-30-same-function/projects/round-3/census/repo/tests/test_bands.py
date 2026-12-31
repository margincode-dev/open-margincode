import unittest
from datetime import date

from register.bands import Person, age_band_counts, load_person

DAY = date(2025, 6, 30)


def person(born, left=None):
    return Person("x", born, "north", left)


class Tests(unittest.TestCase):
    def test_bands(self):
        counts = age_band_counts([person(date(2020, 1, 1)), person(date(1950, 1, 1))], DAY)
        self.assertEqual((counts["0-15"], counts["16-64"], counts["65+"]), (1, 0, 1))

    def test_blank_fields(self):
        row = {"name": " Ann ", "born": "", "ward": "north", "left": ""}
        self.assertEqual(load_person(row), Person("Ann", None, "north"))


if __name__ == "__main__":
    unittest.main()
