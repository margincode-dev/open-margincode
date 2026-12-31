import unittest
from datetime import date

from kennel.pricing import Booking, Dog, stay_cost


def booking(*dogs, **kw):
    return Booking("Ade", date(2025, 3, 1), date(2025, 3, 3), list(dogs), **kw)

class Hidden(unittest.TestCase):
    def test_medication_not_discounted(self):
        b = booking(Dog("l", 30), Dog("s", 8, True))
        self.assertEqual(stay_cost(b), 8200 + 3750 + 600)


if __name__ == '__main__':
    unittest.main()
