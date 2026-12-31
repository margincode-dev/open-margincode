import unittest

from club.ratings import Player, rate_game


class RatingTest(unittest.TestCase):
    def test_established_players_even_game(self):
        white, black = rate_game(Player("A", 1500, 50), Player("B", 1500, 50), "1-0")
        self.assertEqual((white.rating, black.rating), (1510, 1490))
        self.assertEqual((white.games, black.games), (51, 51))

    def test_unknown_result(self):
        with self.assertRaises(ValueError):
            rate_game(Player("A", 1500), Player("B", 1500), "2-0")
