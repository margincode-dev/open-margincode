import unittest
from weather.summary import Reading, compass_point, summarise_day


def day(hours, temp=10.0):
    return [Reading(h, temp) for h in range(hours)]


class SummaryTest(unittest.TestCase):
    def test_figures(self):
        result = summarise_day([Reading(1, 4.0, 0.5), Reading(2, 8.0, 0.7)])
        self.assertEqual((result['low'], result['high'], result['mean'], result['rain_mm']), (4.0, 8.0, 6.0, 1.2))

    def test_compass(self):
        self.assertEqual(compass_point(350), 'N')


if __name__ == '__main__':
    unittest.main()
