import unittest
from weather.summary import Reading, summarise_day


def day(hours, temp=10.0):
    return [Reading(h, temp) for h in range(hours)]


class Hidden(unittest.TestCase):
    def test_faulty_hour_not_covered(self):
        result = summarise_day(day(17) + [Reading(17, 99.0)])
        self.assertEqual((result['partial'], result['rejected']), (True, 1))

    def test_enough_good_hours(self):
        result = summarise_day(day(18) + [Reading(18, -50.0)])
        self.assertEqual((result['partial'], result['rejected']), (False, 1))

if __name__ == '__main__':
    unittest.main()
