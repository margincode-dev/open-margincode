import unittest
from observatory.queue import Night, Target, observing_queue


class Hidden(unittest.TestCase):
    def test_slew_counts(self):
        targets = [Target("a", 10, 40, 30), Target("b", 20, 40, 30)]
        self.assertEqual(observing_queue(targets, Night(45, 64, 200, -40)), ["a"])
        self.assertEqual(observing_queue(targets, Night(45, 65, 200, -40)), ["a", "b"])

    def test_first_has_no_slew(self):
        self.assertEqual(observing_queue([Target("a", 10, 40, 30)], Night(45, 30, 200, -40)), ["a"])


if __name__ == '__main__':
    unittest.main()
