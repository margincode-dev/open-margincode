import unittest
from datetime import date

from register.bands import Person, age_band_counts, load_person

DAY = date(2025, 6, 30)


def person(born, left=None):
    return Person("x", born, "north", left)


class Tests(unittest.TestCase):
    def test_leavers_not_counted(self):
        people = [person(date(2000, 1, 1), date(2025, 1, 1)), person(date(2000, 1, 1), DAY),
                  person(date(2000, 1, 1), date(2025, 7, 1)), person(date(2000, 1, 1))]
        self.assertEqual(age_band_counts(people, DAY)["16-64"], 2)


if __name__ == "__main__":
    unittest.main()
