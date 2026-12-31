import unittest

from shop.stocking import Species, Tank, can_add, max_addable

GUPPY = Species("guppy", 3, 3)


class StockingTest(unittest.TestCase):
    def test_empty_tank(self):
        self.assertEqual(max_addable(Tank(60), GUPPY), 10)
        self.assertTrue(can_add(Tank(60), GUPPY, 10))
        self.assertFalse(can_add(Tank(60), GUPPY, 11))

    def test_full_tank(self):
        self.assertEqual(max_addable(Tank(60, [(GUPPY, 12)]), GUPPY), 0)
