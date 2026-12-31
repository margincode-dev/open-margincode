import unittest
from shop.stocking import Species, Tank, max_addable


class Hidden(unittest.TestCase):
    def test_group_judged_on_adult_room(self):
        self.assertEqual(max_addable(Tank(60), Species('barb', 3, 6, 8)), 0)

    def test_group_reached(self):
        self.assertEqual(max_addable(Tank(96), Species('barb', 3, 6, 8)), 8)


if __name__ == '__main__':
    unittest.main()
