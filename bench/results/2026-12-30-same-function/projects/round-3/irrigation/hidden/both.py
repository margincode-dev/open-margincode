import unittest
from datetime import datetime

from garden.valves import Zone, format_plan, valve_plan

SIX = datetime(2025, 7, 1, 6, 0)


def zone(name, minutes):
    return Zone(name, area_m2=minutes, flow_lpm=4)


class Tests(unittest.TestCase):
    def test_soaks_count_against_the_deadline(self):
        zones = [zone("beans", 30), zone("kale", 10)]
        plan = valve_plan(zones, SIX, 4, 0, stop_by=datetime(2025, 7, 1, 6, 40))
        self.assertEqual(format_plan(plan), ["06:00-06:10 kale"])

    def test_split_zone_that_fits(self):
        plan = valve_plan([zone("beans", 30)], SIX, 4, 0, stop_by=datetime(2025, 7, 1, 6, 45))
        self.assertEqual(format_plan(plan), ["06:00-06:20 beans", "06:35-06:45 beans"])


if __name__ == "__main__":
    unittest.main()
