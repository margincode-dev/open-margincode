import unittest
from club.ratings import Player, rate_game


def ratings(white, black, result):
    return tuple(p.rating for p in rate_game(white, black, result))


class Hidden(unittest.TestCase):
    def test_floor(self):
        self.assertEqual(ratings(Player('A', 1005, 50), Player('B', 1005, 50), '0-1'),
                         (1000, 1015))


if __name__ == '__main__':
    unittest.main()
