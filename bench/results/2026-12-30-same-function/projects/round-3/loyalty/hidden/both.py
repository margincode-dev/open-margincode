import unittest

from loyalty.points import Item, Member, Purchase, points_for


def earn(cents, tier="basic", voucher=0):
    return points_for(Purchase([Item("x", "grocery", cents)], voucher), Member("Sam", tier))

class Hidden(unittest.TestCase):
    def test_bonus_not_multiplied(self):
        self.assertEqual(earn(6000, "gold"), 115)


if __name__ == '__main__':
    unittest.main()
