import unittest
from deck.loading import Deck, Vehicle, plan_loading


def plates(result):
    return tuple([v.plate for v in part] for part in result)


class Hidden(unittest.TestCase):
    def test_emergency_first_in_booking_order(self):
        queue = [Vehicle('A', 450, 1000), Vehicle('E', 450, 1000, True),
                 Vehicle('B', 450, 1000), Vehicle('F', 450, 1000, True)]
        self.assertEqual(plates(plan_loading(Deck(1500, 99000), queue)),
                         (['E', 'F', 'A'], ['B']))


if __name__ == '__main__':
    unittest.main()
