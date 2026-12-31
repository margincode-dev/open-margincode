import unittest
from compost.mix import MATERIALS, Material, batch_ratio


class Hidden(unittest.TestCase):
    def test_new_material(self):
        extra = {"hay": Material(0.45, 0.015, 0.10)}
        self.assertEqual(batch_ratio([("hay", 10)], extra=extra), 30.0)

    def test_override_without_touching_table(self):
        extra = {"straw": Material(0.40, 0.010, 0.10)}
        self.assertEqual(batch_ratio([("straw", 10)], extra=extra), 40.0)
        self.assertEqual(MATERIALS["straw"].nitrogen, 0.006)
        self.assertEqual(batch_ratio([("straw", 10)]), 75.0)


if __name__ == '__main__':
    unittest.main()
