import unittest
from warehouse.reorder import Item, reorder_quantity


class Hidden(unittest.TestCase):
    def test_rounds_up(self):
        item = Item("x", 5, 3, 3, pack_size=10)
        self.assertEqual(reorder_quantity(item, [2]), 20)

    def test_exact_and_none(self):
        self.assertEqual(reorder_quantity(Item("x", 5, 3, 3, pack_size=6), [2]), 12)
        self.assertEqual(reorder_quantity(Item("x", 50, 0, 3, pack_size=6), [2]), 0)


if __name__ == '__main__':
    unittest.main()
