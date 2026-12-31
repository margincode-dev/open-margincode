import unittest
from datetime import date, timedelta

from hire.charges import Hire, Tool, due_at_counter, hire_charge

DRILL = Tool("D1", "drill", 1005, 4000, deposit=5000)
OUT = date(2025, 4, 1)


def back(days):
    return OUT + timedelta(days=days)


class Tests(unittest.TestCase):
    def test_waiver_on_weekly_price(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(7), waiver=True), 4400)
        self.assertEqual(hire_charge(DRILL, OUT, back(8), waiver=True), 5505)


if __name__ == "__main__":
    unittest.main()
