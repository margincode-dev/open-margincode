import unittest
from datetime import date

from pharmacy.refills import Prescription, refill_date, reminder


class RefillTest(unittest.TestCase):
    def test_few_days_before_running_out(self):
        p = Prescription("Ana", "statin", 30, 1, date(2025, 3, 4), 2)
        self.assertEqual(refill_date(p, date(2025, 3, 10)), date(2025, 3, 31))

    def test_no_refills(self):
        p = Prescription("Ana", "statin", 30, 1, date(2025, 3, 3), 0)
        self.assertIsNone(reminder(p, date(2025, 3, 10)))
