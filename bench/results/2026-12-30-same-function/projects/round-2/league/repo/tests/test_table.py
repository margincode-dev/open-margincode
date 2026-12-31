import unittest

from league.table import Result, leader, standings


class TableTest(unittest.TestCase):
    def test_points(self):
        table = standings([Result("Ants", "Bees", 2, 0), Result("Cats", "Dogs", 1, 1)])
        self.assertEqual([(r.team, r.points) for r in table],
                         [("Ants", 3), ("Cats", 1), ("Dogs", 1), ("Bees", 0)])

    def test_leader(self):
        self.assertIsNone(leader([]))
        self.assertEqual(leader([Result("Ants", "Bees", 0, 1)]), "Bees")
