import unittest

from hiking.routes import Leg, Route, estimate_minutes


def route(km, ascent=0, **kw):
    return Route("r", [Leg("l", km, ascent)], **kw)

class Hidden(unittest.TestCase):
    def test_one_rest(self):
        self.assertEqual(estimate_minutes(route(5)), 70)

    def test_no_rest_under_an_hour(self):
        self.assertEqual(estimate_minutes(route(4, 100)), 60)

    def test_two_rests_after_pace(self):
        self.assertEqual(estimate_minutes(route(5), pace=2.0), 140)


if __name__ == '__main__':
    unittest.main()
