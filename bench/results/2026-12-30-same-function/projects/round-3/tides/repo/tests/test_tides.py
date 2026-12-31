import unittest
from datetime import datetime

from harbour.tides import load_readings, notice, safe_windows


class TideTest(unittest.TestCase):
    def setUp(self):
        self.samples = load_readings(["2025-03-04T06:00,250", "2025-03-04T05:00,100",
                                      "# survey", "2025-03-04T07:00,260"])

    def test_window(self):
        self.assertEqual(safe_windows(self.samples, 200),
                         [(datetime(2025, 3, 4, 6), datetime(2025, 3, 4, 7))])

    def test_notice(self):
        self.assertEqual(notice(self.samples, 200), "Safe passage: 06:00-07:00")
        self.assertEqual(notice(self.samples, 900), "No safe passage")
