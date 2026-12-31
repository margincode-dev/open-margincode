import unittest
from datetime import date

from register.bands import Person, age_band_counts, load_person

DAY = date(2025, 6, 30)


def person(born, left=None):
    return Person("x", born, "north", left)


class Tests(unittest.TestCase):
    def test_leaver_with_unknown_age_not_counted(self):
        people = [person(None, date(2025, 1, 1)), person(None),
                  person(date(2000, 1, 1), date(2025, 1, 1))]
        counts = age_band_counts(people, DAY)
        self.assertEqual(counts["unknown"], 1)
        self.assertEqual(counts["16-64"], 0)


if __name__ == "__main__":
    unittest.main()
