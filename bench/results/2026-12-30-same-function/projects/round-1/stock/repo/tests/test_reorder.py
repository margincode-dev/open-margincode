import unittest

from warehouse.reorder import Item, days_of_cover, plan, reorder_quantity


class ReorderTest(unittest.TestCase):
    def test_orders_the_shortfall(self):
        item = Item("x", on_hand=5, on_order=3, lead_days=3)
        self.assertEqual(reorder_quantity(item, [2, 2]), 12)

    def test_enough_stock(self):
        item = Item("x", on_hand=100, on_order=0, lead_days=3)
        self.assertEqual(plan([item], {"x": [2]}), {})
        self.assertEqual(days_of_cover(item, [2]), 50)
