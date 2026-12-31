import unittest

from hiking.routes import Leg, Route, estimate_minutes


def route(km, ascent=0, **kw):
    return Route("r", [Leg("l", km, ascent)], **kw)

class Hidden(unittest.TestCase):
    def test_rests_from_winter_time(self):
        self.assertEqual(estimate_minutes(route(4, winter=True)), 70)


if __name__ == '__main__':
    unittest.main()
