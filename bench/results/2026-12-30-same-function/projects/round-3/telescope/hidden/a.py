import unittest
from observatory.queue import Night, Target, observing_queue


class Hidden(unittest.TestCase):
    def test_near_moon_skipped(self):
        targets = [Target("near", 100, 10, 30, 3), Target("far", 200, 10, 30)]
        self.assertEqual(observing_queue(targets, Night(45, 120, 110, 10)), ["far"])

    def test_outside_limit_kept(self):
        targets = [Target("edge", 100, 41, 30)]
        self.assertEqual(observing_queue(targets, Night(45, 120, 100, 10)), ["edge"])


if __name__ == '__main__':
    unittest.main()
