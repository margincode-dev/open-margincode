import unittest
from deck.loading import Deck, Vehicle, plan_loading


def plates(result):
    return tuple([v.plate for v in part] for part in result)


class Hidden(unittest.TestCase):
    def test_weight_limit(self):
        queue = [Vehicle('A', 400, 2000), Vehicle('B', 400, 1500), Vehicle('C', 400, 1000)]
        self.assertEqual(plates(plan_loading(Deck(5000, 3000), queue)),
                         (['A', 'C'], ['B']))


if __name__ == '__main__':
    unittest.main()
