import unittest
from datetime import datetime
from scheduler.jobs import Job, describe, next_run


class Hidden(unittest.TestCase):
    def test_formats(self):
        for minutes, text in ((90, "1h 30m"), (120, "2h"), (45, "45m")):
            self.assertEqual(describe(Job("r", 9, timeout_minutes=minutes)),
                             f"r: daily at 09:00, stops after {text}")

    def test_paused_last(self):
        self.assertEqual(describe(Job("r", 9, paused=True, timeout_minutes=5)),
                         "r: daily at 09:00, stops after 5m (paused)")

    def test_no_timeout(self):
        self.assertEqual(describe(Job("r", 9)), "r: daily at 09:00")


if __name__ == '__main__':
    unittest.main()
