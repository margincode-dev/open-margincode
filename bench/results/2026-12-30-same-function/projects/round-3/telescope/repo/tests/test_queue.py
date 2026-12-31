import unittest

from observatory.queue import Night, Target, observing_queue, queue_report


class QueueTest(unittest.TestCase):
    def test_priority_first(self):
        targets = [Target("M31", 10, 41, 30), Target("M42", 84, -5, 30, 2)]
        self.assertEqual(observing_queue(targets, Night(45, 120, 250, -20)), ["M42", "M31"])

    def test_too_low(self):
        self.assertEqual(queue_report([Target("LMC", 80, -69, 10)], Night(45, 60)), "nothing to observe")
