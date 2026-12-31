import unittest
from datetime import date
from workouts.log import Set, weekly_volume

M = date(2025, 3, 3)


class Hidden(unittest.TestCase):
    def test_pounds(self):
        sets = [Set(M, "squat", 10, 100, "lb"), Set(M, "squat", 1, 10)]
        self.assertEqual(weekly_volume(sets, M), {"squat": 463.6})

    def test_unknown_unit(self):
        with self.assertRaises(ValueError):
            weekly_volume([Set(M, "squat", 1, 1, "stone")], M)


if __name__ == '__main__':
    unittest.main()
