import unittest
from allotment.watering import Bed, day_plan

BEDS = [Bed("beans", 4, 5, 1), Bed("kale", 3, 4, 2), Bed("squash", 6, 6, 3)]


class Hidden(unittest.TestCase):
    def test_rain_before_the_limit(self):
        self.assertEqual(day_plan(BEDS, rain_mm=2, available=20), [("beans", 12), ("kale", 6), ("squash", 2)])

    def test_rained_off_bed_uses_no_water(self):
        self.assertEqual(day_plan(BEDS, rain_mm=4, available=10), [("beans", 4), ("squash", 6)])


if __name__ == '__main__':
    unittest.main()
