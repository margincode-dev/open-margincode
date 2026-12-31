import unittest

from loyalty.points import Item, Member, Purchase, points_for


class PointsTest(unittest.TestCase):
    def test_excluded_and_voucher(self):
        basket = Purchase([Item("tea", "grocery", 450, 2), Item("card", "gift card", 2000)], 100)
        self.assertEqual(points_for(basket, Member("Sam")), 8)
