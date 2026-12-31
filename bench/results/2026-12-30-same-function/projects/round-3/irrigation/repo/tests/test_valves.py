import unittest
from datetime import datetime

from garden.valves import Zone, format_plan, valve_plan

SIX = datetime(2025, 7, 1, 6, 0)


def zone(name, minutes):
    return Zone(name, area_m2=minutes, flow_lpm=4)


class Tests(unittest.TestCase):
    def test_one_after_another(self):
        plan = valve_plan([zone("beans", 10), zone("kale", 5)], SIX, 4, 0)
        self.assertEqual(format_plan(plan), ["06:00-06:10 beans", "06:10-06:15 kale"])

    def test_rain_covers_it(self):
        self.assertEqual(valve_plan([zone("beans", 10)], SIX, 4, 5), [])


if __name__ == "__main__":
    unittest.main()
