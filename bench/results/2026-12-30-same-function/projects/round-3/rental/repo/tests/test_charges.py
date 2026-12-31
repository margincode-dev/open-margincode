import unittest
from datetime import date, timedelta

from hire.charges import Hire, Tool, due_at_counter, hire_charge

DRILL = Tool("D1", "drill", 1005, 4000, deposit=5000)
OUT = date(2025, 4, 1)


def back(days):
    return OUT + timedelta(days=days)


class Tests(unittest.TestCase):
    def test_days(self):
        self.assertEqual(hire_charge(DRILL, OUT, back(2)), 2010)
        self.assertEqual(hire_charge(DRILL, OUT, back(0)), 1005)

    def test_counter_adds_deposit(self):
        self.assertEqual(due_at_counter(Hire(DRILL, "Sam", OUT, back(1))), 6005)


if __name__ == "__main__":
    unittest.main()
