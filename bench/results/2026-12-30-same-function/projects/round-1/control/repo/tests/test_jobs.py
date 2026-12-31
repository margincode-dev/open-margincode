import unittest
from datetime import datetime

from scheduler.jobs import Job, describe, next_run, upcoming


class JobsTest(unittest.TestCase):
    def test_next_run(self):
        job = Job("backup", 2, 30)
        self.assertEqual(next_run(job, datetime(2025, 3, 4, 2, 30)), datetime(2025, 3, 5, 2, 30))
        self.assertEqual(upcoming([Job("x", 1, paused=True)], datetime(2025, 3, 4)), [])

    def test_describe(self):
        self.assertEqual(describe(Job("backup", 2, paused=True)), "backup: daily at 02:00 (paused)")
