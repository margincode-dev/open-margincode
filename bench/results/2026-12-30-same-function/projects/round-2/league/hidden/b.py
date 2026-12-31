import unittest
from league.table import Result, standings


def order(table):
    return [row.team for row in table]


class Hidden(unittest.TestCase):
    def test_points_taken_off(self):
        table = standings([Result("Ants", "Bees", 1, 0)], {"Ants": 4})
        self.assertEqual([(r.team, r.points) for r in table], [("Bees", 0), ("Ants", -1)])

    def test_deducted_team_below_level_team(self):
        results = [Result("Ants", "Cats", 1, 0), Result("Ants", "Dogs", 1, 0),
                   Result("Bees", "Cats", 1, 0)]
        self.assertEqual(order(standings(results, {"Ants": 3}))[:2], ["Bees", "Ants"])


if __name__ == '__main__':
    unittest.main()
