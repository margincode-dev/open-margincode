import unittest
from club.ratings import Player, rate_game


def ratings(white, black, result):
    return tuple(p.rating for p in rate_game(white, black, result))


class Hidden(unittest.TestCase):
    def test_new_player_moves_faster(self):
        self.assertEqual(ratings(Player('A', 1500, 29), Player('B', 1500, 30), '1-0'),
                         (1520, 1490))

    def test_new_black_player(self):
        self.assertEqual(ratings(Player('A', 1500, 40), Player('B', 1500, 0), '1-0'),
                         (1510, 1480))


if __name__ == '__main__':
    unittest.main()
