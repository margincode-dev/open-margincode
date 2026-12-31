import unittest
from datetime import date

from register.bands import Person, age_band_counts, load_person

DAY = date(2025, 6, 30)


def person(born, left=None):
    return Person("x", born, "north", left)


class Tests(unittest.TestCase):
    def test_unknown_birth_date(self):
        counts = age_band_counts([person(None), person(None), person(date(2000, 1, 1))], DAY)
        self.assertEqual(counts["unknown"], 2)
        self.assertEqual(counts["16-64"], 1)

    def test_unknown_column_always_present(self):
        self.assertEqual(age_band_counts([], DAY)["unknown"], 0)


if __name__ == "__main__":
    unittest.main()
