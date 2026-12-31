import unittest

from bakery.oven import Batch, clock, plan_oven, rota


class OvenTest(unittest.TestCase):
    def test_back_to_back(self):
        slots = plan_oven([Batch("rye", 40, 230), Batch("tin", 35, 230)], 300)
        self.assertEqual(rota(slots), "05:00-05:40 rye\n05:40-06:15 tin")

    def test_clock(self):
        self.assertEqual(clock(65), "01:05")
