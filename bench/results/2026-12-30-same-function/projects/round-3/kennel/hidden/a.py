import unittest
from datetime import date

from kennel.pricing import Booking, Dog, stay_cost


def booking(*dogs, **kw):
    return Booking("Ade", date(2025, 3, 1), date(2025, 3, 3), list(dogs), **kw)

class Hidden(unittest.TestCase):
    def test_second_dog_discounted(self):
        self.assertEqual(stay_cost(booking(Dog("s", 8), Dog("l", 30))), 8200 + 3750)

    def test_three_dogs_and_late_fee_in_full(self):
        b = booking(Dog("a", 30), Dog("b", 30), Dog("c", 12), late_pickup=True)
        self.assertEqual(stay_cost(b), 8200 + 6150 + 4800 + 1500)


if __name__ == '__main__':
    unittest.main()
