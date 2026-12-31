import unittest
from datetime import date
from workouts.log import Set, weekly_volume

M = date(2025, 3, 3)


class Hidden(unittest.TestCase):
    def test_bodyweight(self):
        sets = [Set(M, "dip", 10, 0), Set(M, "dip", 5, 20)]
        self.assertEqual(weekly_volume(sets, M, bodyweight_kg=70), {"dip": 800.0})

    def test_without_it(self):
        self.assertEqual(weekly_volume([Set(M, "dip", 10, 0)], M).get("dip", 0), 0)


if __name__ == '__main__':
    unittest.main()
