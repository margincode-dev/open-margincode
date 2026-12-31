import unittest
from league.table import Result, standings


def order(table):
    return [row.team for row in table]


class Hidden(unittest.TestCase):
    def test_deduction_outweighs_goals(self):
        results = [Result("Ants", "Cats", 9, 0), Result("Ants", "Dogs", 9, 0),
                   Result("Bees", "Cats", 1, 0)]
        self.assertEqual(order(standings(results, {"Ants": 3}))[:2], ["Bees", "Ants"])

    def test_goals_still_break_other_ties(self):
        results = [Result("Ants", "Cats", 1, 0), Result("Bees", "Dogs", 4, 0),
                   Result("Eels", "Foxes", 1, 0), Result("Eels", "Foxes", 1, 0)]
        table = standings(results, {"Eels": 3})
        self.assertEqual(order(table)[:3], ["Bees", "Ants", "Eels"])


if __name__ == '__main__':
    unittest.main()
