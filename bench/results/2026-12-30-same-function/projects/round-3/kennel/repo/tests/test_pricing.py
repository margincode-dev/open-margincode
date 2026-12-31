import unittest
from datetime import date

from kennel.pricing import Booking, Dog, count_nights, stay_cost


class StayCostTest(unittest.TestCase):
    def test_one_dog(self):
        booking = Booking("Ade", date(2025, 3, 1), date(2025, 3, 4), [Dog("Pip", 8)])
        self.assertEqual(stay_cost(booking), 7500)

    def test_same_day_is_one_night(self):
        self.assertEqual(count_nights(date(2025, 3, 1), date(2025, 3, 1)), 1)
