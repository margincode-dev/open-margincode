import unittest
from allotment.watering import Bed, day_plan

BEDS = [Bed("beans", 4, 5, 1), Bed("kale", 3, 4, 2), Bed("squash", 6, 6, 3)]


class Hidden(unittest.TestCase):
    def test_runs_out(self):
        self.assertEqual(day_plan(BEDS, available=25), [("beans", 20), ("kale", 5)])

    def test_empty_butt_and_unlimited(self):
        self.assertEqual(day_plan(BEDS, available=0), [])
        self.assertEqual(day_plan(BEDS), [("beans", 20), ("kale", 12), ("squash", 36)])


if __name__ == '__main__':
    unittest.main()
