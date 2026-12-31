import unittest
from layers.config import merge


class Hidden(unittest.TestCase):
    def test_remove(self):
        base = {"a": 1, "s": {"x": 1, "y": 2}}
        self.assertEqual(merge(base, {"a": None, "s": {"x": None}, "zz": None}), {"s": {"y": 2}})
        self.assertEqual(base, {"a": 1, "s": {"x": 1, "y": 2}})

    def test_nulls_elsewhere_stay(self):
        self.assertEqual(merge({}, {"l": [None], "n": {"k": None}}), {"l": [None], "n": {"k": None}})


if __name__ == '__main__':
    unittest.main()
