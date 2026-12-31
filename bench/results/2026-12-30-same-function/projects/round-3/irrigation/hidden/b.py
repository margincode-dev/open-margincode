import unittest
from datetime import datetime

from garden.valves import Zone, format_plan, valve_plan

SIX = datetime(2025, 7, 1, 6, 0)


def zone(name, minutes):
    return Zone(name, area_m2=minutes, flow_lpm=4)


class Tests(unittest.TestCase):
    def test_zone_past_deadline_left_out(self):
        zones = [zone("beans", 10), zone("kale", 15), zone("leek", 10)]
        plan = valve_plan(zones, SIX, 4, 0, stop_by=datetime(2025, 7, 1, 6, 20))
        self.assertEqual(format_plan(plan), ["06:00-06:10 beans", "06:10-06:20 leek"])


if __name__ == "__main__":
    unittest.main()
