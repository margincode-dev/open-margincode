import unittest
from shop.stocking import Species, Tank, max_addable


class Hidden(unittest.TestCase):
    def test_group_too_small(self):
        self.assertEqual(max_addable(Tank(30), Species('tetra', 3, 3, 6)), 0)

    def test_existing_fish_count(self):
        tetra = Species('tetra', 3, 3, 6)
        self.assertEqual(max_addable(Tank(36, [(tetra, 4)]), tetra), 2)


if __name__ == '__main__':
    unittest.main()
