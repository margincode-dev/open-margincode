import unittest
from datetime import date

from kennel.pricing import Booking, Dog, stay_cost


def booking(*dogs, **kw):
    return Booking("Ade", date(2025, 3, 1), date(2025, 3, 3), list(dogs), **kw)

class Hidden(unittest.TestCase):
    def test_medication_per_night(self):
        self.assertEqual(stay_cost(booking(Dog("s", 8, True))), 5600)

    def test_no_medication_no_fee(self):
        self.assertEqual(stay_cost(booking(Dog("s", 8))), 5000)


if __name__ == '__main__':
    unittest.main()
