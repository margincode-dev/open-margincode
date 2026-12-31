import unittest
from shop.stocking import Species, Tank, max_addable


class Hidden(unittest.TestCase):
    def test_adult_size(self):
        self.assertEqual(max_addable(Tank(120), Species('barb', 3, 6)), 10)


if __name__ == '__main__':
    unittest.main()
