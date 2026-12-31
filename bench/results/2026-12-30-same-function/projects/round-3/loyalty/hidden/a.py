import unittest

from loyalty.points import Item, Member, Purchase, points_for


def earn(cents, tier="basic", voucher=0):
    return points_for(Purchase([Item("x", "grocery", cents)], voucher), Member("Sam", tier))

class Hidden(unittest.TestCase):
    def test_rates(self):
        self.assertEqual(earn(2000, "silver"), 25)
        self.assertEqual(earn(2000, "gold"), 30)
        self.assertEqual(earn(2000, "staff"), 20)

    def test_rounded_once(self):
        self.assertEqual(earn(199, "gold"), 2)


if __name__ == '__main__':
    unittest.main()
