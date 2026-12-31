import unittest
from observatory.queue import Night, Target, observing_queue


class Hidden(unittest.TestCase):
    def test_moon_target_costs_no_slew(self):
        targets = [Target("near", 100, 10, 30, 3), Target("far", 200, 10, 30)]
        self.assertEqual(observing_queue(targets, Night(45, 30, 110, 10)), ["far"])

    def test_skipped_target_between_two(self):
        targets = [Target("a", 200, 10, 30, 3), Target("near", 100, 10, 30, 2), Target("b", 220, 10, 30)]
        self.assertEqual(observing_queue(targets, Night(45, 65, 110, 10)), ["a", "b"])
        self.assertEqual(observing_queue(targets, Night(45, 64, 110, 10)), ["a"])


if __name__ == '__main__':
    unittest.main()
