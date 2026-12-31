import unittest
from datetime import datetime
from scheduler.jobs import Job, describe, next_run


class Hidden(unittest.TestCase):
    def test_together(self):
        job = Job("r", 9, weekdays_only=True, timeout_minutes=61)
        self.assertEqual(next_run(job, datetime(2025, 3, 7, 10)), datetime(2025, 3, 10, 9))
        self.assertEqual(describe(job), "r: daily at 09:00, stops after 1h 1m")


if __name__ == '__main__':
    unittest.main()
