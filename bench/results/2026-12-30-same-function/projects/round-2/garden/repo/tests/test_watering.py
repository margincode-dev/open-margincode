import unittest

from allotment.watering import Bed, cans, day_plan


class DayPlanTest(unittest.TestCase):
    def test_priority_order(self):
        beds = [Bed("kale", 2, 3, 2), Bed("beans", 1, 5, 1), Bed("bare", 3, 0)]
        self.assertEqual(day_plan(beds), [("beans", 5), ("kale", 6)])

    def test_cans(self):
        self.assertEqual(cans(21), 3)
