import unittest
from datetime import datetime

from garden.valves import Zone, format_plan, valve_plan

SIX = datetime(2025, 7, 1, 6, 0)


def zone(name, minutes):
    return Zone(name, area_m2=minutes, flow_lpm=4)


class Tests(unittest.TestCase):
    def test_cycle_and_soak(self):
        plan = valve_plan([zone("beans", 45), zone("kale", 5)], SIX, 4, 0)
        self.assertEqual(format_plan(plan), ["06:00-06:20 beans", "06:35-06:55 beans",
                                             "07:10-07:15 beans", "07:15-07:20 kale"])

    def test_exact_cycle_not_split(self):
        plan = valve_plan([zone("beans", 20)], SIX, 4, 0)
        self.assertEqual(format_plan(plan), ["06:00-06:20 beans"])


if __name__ == "__main__":
    unittest.main()
