import unittest

from hiking.routes import Leg, Route, estimate_minutes


def route(km, ascent=0, **kw):
    return Route("r", [Leg("l", km, ascent)], **kw)

class Hidden(unittest.TestCase):
    def test_winter_longer(self):
        self.assertEqual(estimate_minutes(route(3, winter=True)), 45)

    def test_winter_with_pace(self):
        self.assertEqual(estimate_minutes(route(2, winter=True), pace=1.5), 45)


if __name__ == '__main__':
    unittest.main()
