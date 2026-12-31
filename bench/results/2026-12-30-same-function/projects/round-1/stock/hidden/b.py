import unittest
from warehouse.reorder import Item, reorder_quantity


class Hidden(unittest.TestCase):
    def test_capped(self):
        item = Item("x", 5, 3, 3, max_stock=15)
        self.assertEqual(reorder_quantity(item, [2]), 7)

    def test_already_over(self):
        item = Item("x", 5, 3, 3, max_stock=6)
        self.assertEqual(reorder_quantity(item, [2]), 0)


if __name__ == '__main__':
    unittest.main()
