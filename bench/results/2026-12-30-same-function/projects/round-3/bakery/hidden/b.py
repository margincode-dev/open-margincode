import unittest
from bakery.oven import Batch, plan_oven


def times(batches):
    return [(s.begin, s.end) for s in plan_oven(batches, 300)]


class Hidden(unittest.TestCase):
    def test_waits_for_dough(self):
        got = times([Batch("a", 30, 230, ready=320), Batch("b", 20, 230, ready=310),
                     Batch("c", 10, 230, ready=400)])
        self.assertEqual(got, [(320, 350), (350, 370), (400, 410)])


if __name__ == '__main__':
    unittest.main()
