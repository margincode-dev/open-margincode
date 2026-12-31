import unittest
from datetime import date

from workouts.log import Set, parse_line, weekly_volume

MONDAY = date(2025, 3, 3)


class VolumeTest(unittest.TestCase):
    def test_volume(self):
        sets = [parse_line("2025-03-03,Squat,5,100"), parse_line("2025-03-10,squat,5,100")]
        self.assertEqual(weekly_volume(sets, MONDAY), {"squat": 500.0})

    def test_no_reps_is_left_out(self):
        self.assertEqual(weekly_volume([Set(MONDAY, "squat", 0, 100)], MONDAY), {})
