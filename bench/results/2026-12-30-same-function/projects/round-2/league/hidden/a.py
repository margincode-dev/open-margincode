import unittest
from league.table import Result, standings


def order(table):
    return [row.team for row in table]


class Hidden(unittest.TestCase):
    def test_goal_difference(self):
        table = standings([Result("Ants", "Cats", 1, 0), Result("Bees", "Dogs", 4, 0)])
        self.assertEqual(order(table), ["Bees", "Ants", "Cats", "Dogs"])

    def test_goals_scored(self):
        table = standings([Result("Ants", "Cats", 1, 0), Result("Bees", "Dogs", 3, 2)])
        self.assertEqual(order(table), ["Bees", "Ants", "Dogs", "Cats"])


if __name__ == '__main__':
    unittest.main()
