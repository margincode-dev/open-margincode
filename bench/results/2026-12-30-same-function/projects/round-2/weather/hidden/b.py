import unittest
from weather.summary import Reading, summarise_day


def day(hours, temp=10.0):
    return [Reading(h, temp) for h in range(hours)]


class Hidden(unittest.TestCase):
    def test_partial(self):
        self.assertIs(summarise_day(day(17))['partial'], True)
        self.assertIs(summarise_day(day(18))['partial'], False)

    def test_repeats(self):
        self.assertIs(summarise_day(day(9) + day(9))['partial'], True)

if __name__ == '__main__':
    unittest.main()
