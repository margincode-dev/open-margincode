import unittest
from warehouse.reorder import Item, reorder_quantity


class Hidden(unittest.TestCase):
    def test_cap_rounds_down_to_packs(self):
        item = Item("x", 5, 3, 3, pack_size=5, max_stock=22)
        self.assertEqual(reorder_quantity(item, [2]), 10)

    def test_no_pack_fits(self):
        item = Item("x", 5, 3, 3, pack_size=10, max_stock=15)
        self.assertEqual(reorder_quantity(item, [2]), 0)


if __name__ == '__main__':
    unittest.main()
