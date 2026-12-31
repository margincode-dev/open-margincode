import unittest
from datetime import datetime
from scheduler.jobs import Job, describe, next_run


class Hidden(unittest.TestCase):
    def test_friday_to_monday(self):
        job = Job("r", 9, weekdays_only=True)
        self.assertEqual(next_run(job, datetime(2025, 3, 7, 10)), datetime(2025, 3, 10, 9))
        self.assertEqual(next_run(job, datetime(2025, 3, 8, 1)), datetime(2025, 3, 10, 9))

    def test_others_unchanged(self):
        self.assertEqual(next_run(Job("r", 9), datetime(2025, 3, 7, 10)), datetime(2025, 3, 8, 9))


if __name__ == '__main__':
    unittest.main()
