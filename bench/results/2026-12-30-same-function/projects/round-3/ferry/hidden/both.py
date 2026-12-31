import unittest
from deck.loading import Deck, Vehicle, plan_loading


def plates(result):
    return tuple([v.plate for v in part] for part in result)


class Hidden(unittest.TestCase):
    def test_priority_takes_the_weight_first(self):
        queue = [Vehicle('A', 400, 2000), Vehicle('E', 400, 2000, True), Vehicle('B', 400, 1000)]
        self.assertEqual(plates(plan_loading(Deck(5000, 3000), queue)),
                         (['E', 'B'], ['A']))

    def test_emergency_still_limited(self):
        queue = [Vehicle('A', 400, 1000), Vehicle('E', 400, 4000, True)]
        self.assertEqual(plates(plan_loading(Deck(5000, 3000), queue)),
                         (['A'], ['E']))


if __name__ == '__main__':
    unittest.main()
