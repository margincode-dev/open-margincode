import unittest
from datetime import date, timedelta

from hire.charges import Hire, Tool, due_at_counter, hire_charge

DRILL = Tool("D1", "drill", 1005, 4000, deposit=5000)
OUT = date(2025, 4, 1)


def back(days):
    return OUT + timedelta(days=days)


class Tests(unittest.TestCase):
    def test_full_weeks(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(7)), 4000)
        self.assertEqual(hire_charge(DRILL, OUT, back(16)), 10010)

    def test_odd_days_capped_at_week(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(6)), 4000)
        self.assertEqual(hire_charge(DRILL, OUT, back(13)), 8000)


if __name__ == "__main__":
    unittest.main()
