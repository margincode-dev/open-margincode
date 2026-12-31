import unittest
from datetime import date, timedelta

from hire.charges import Hire, Tool, due_at_counter, hire_charge

DRILL = Tool("D1", "drill", 1005, 4000, deposit=5000)
OUT = date(2025, 4, 1)


def back(days):
    return OUT + timedelta(days=days)


class Tests(unittest.TestCase):
    def test_waiver_adds_ten_percent(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(1), waiver=True), 1105)

    def test_waiver_off_by_default(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(1)), 1005)


if __name__ == "__main__":
    unittest.main()
