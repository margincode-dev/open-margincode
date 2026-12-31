import unittest
from compost.mix import MATERIALS, Material, batch_ratio


class Hidden(unittest.TestCase):
    def test_advice(self):
        self.assertEqual(batch_ratio([("straw", 10)], with_advice=True), (75.0, "add greens"))
        self.assertEqual(batch_ratio([("grass clippings", 10)], with_advice=True), (15.0, "add browns"))
        self.assertEqual(batch_ratio([("coffee grounds", 10), ("straw", 3)], with_advice=True)[1], "balanced")

    def test_plain_number_by_default(self):
        self.assertEqual(batch_ratio([("straw", 10)]), 75.0)


if __name__ == '__main__':
    unittest.main()
