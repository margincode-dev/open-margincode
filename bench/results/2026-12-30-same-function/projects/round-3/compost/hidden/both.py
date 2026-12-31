import unittest
from compost.mix import MATERIALS, Material, batch_ratio


class Hidden(unittest.TestCase):
    def test_advice_uses_own_materials(self):
        extra = {"straw": Material(0.45, 0.015, 0.10)}
        self.assertEqual(batch_ratio([("straw", 10)], extra=extra, with_advice=True), (30.0, "balanced"))


if __name__ == '__main__':
    unittest.main()
