import unittest

from layers.config import get, merge


class MergeTest(unittest.TestCase):
    def test_nested_merge(self):
        base = {"server": {"port": 80, "host": "a"}}
        merged = merge(base, {"server": {"port": 81}})
        self.assertEqual(merged, {"server": {"port": 81, "host": "a"}})
        self.assertEqual(base["server"]["port"], 80)

    def test_get(self):
        self.assertEqual(get({"a": {"b": 1}}, "a.b"), 1)
