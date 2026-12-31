import unittest
from datetime import date
from workouts.log import Set, weekly_volume

M = date(2025, 3, 3)


class Hidden(unittest.TestCase):
    def test_bodyweight_in_kg_for_pound_sets(self):
        sets = [Set(M, "dip", 10, 0, "lb"), Set(M, "dip", 10, 10, "lb")]
        self.assertEqual(weekly_volume(sets, M, bodyweight_kg=70), {"dip": 745.4})


if __name__ == '__main__':
    unittest.main()
