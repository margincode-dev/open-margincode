import unittest
from weather.summary import Reading, summarise_day


def day(hours, temp=10.0):
    return [Reading(h, temp) for h in range(hours)]


class Hidden(unittest.TestCase):
    def test_faults_ignored(self):
        result = summarise_day([Reading(1, 10.0), Reading(2, 99.0, 5.0, 180), Reading(3, -41.0, 2.0, 180)])
        self.assertEqual((result['high'], result['low'], result['rain_mm'], result['wind'], result['rejected']),
                         (10.0, 10.0, 0.0, 'N', 2))

    def test_limits_valid(self):
        self.assertEqual(summarise_day([Reading(1, -40.0), Reading(2, 50.0)])['rejected'], 0)

    def test_all_faulty(self):
        with self.assertRaises(ValueError):
            summarise_day([Reading(1, 80.0)])

if __name__ == '__main__':
    unittest.main()
