import unittest

from loyalty.points import Item, Member, Purchase, points_for


def earn(cents, tier="basic", voucher=0):
    return points_for(Purchase([Item("x", "grocery", cents)], voucher), Member("Sam", tier))

class Hidden(unittest.TestCase):
    def test_bonus_at_threshold(self):
        self.assertEqual(earn(5000), 75)
        self.assertEqual(earn(4999), 49)

    def test_voucher_counts_first(self):
        self.assertEqual(earn(5200, voucher=300), 49)


if __name__ == '__main__':
    unittest.main()
