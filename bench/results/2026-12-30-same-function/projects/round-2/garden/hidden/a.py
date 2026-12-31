import unittest
from allotment.watering import Bed, day_plan

BEDS = [Bed("beans", 4, 5, 1), Bed("kale", 3, 4, 2), Bed("squash", 6, 6, 3)]


class Hidden(unittest.TestCase):
    def test_rain_taken_off(self):
        self.assertEqual(day_plan(BEDS, rain_mm=4), [("beans", 4), ("squash", 12)])

    def test_heavy_rain(self):
        self.assertEqual(day_plan(BEDS, rain_mm=10), [])


if __name__ == '__main__':
    unittest.main()
