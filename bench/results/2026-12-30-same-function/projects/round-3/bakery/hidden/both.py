import unittest
from bakery.oven import Batch, plan_oven


def times(batches):
    return [(s.begin, s.end) for s in plan_oven(batches, 300)]


class Hidden(unittest.TestCase):
    def test_change_happens_while_waiting(self):
        got = times([Batch("a", 30, 230), Batch("b", 20, 180, ready=360)])
        self.assertEqual(got, [(300, 330), (360, 380)])

    def test_change_outlasts_wait(self):
        got = times([Batch("a", 30, 230), Batch("b", 20, 180, ready=335)])
        self.assertEqual(got, [(300, 330), (340, 360)])


if __name__ == '__main__':
    unittest.main()
