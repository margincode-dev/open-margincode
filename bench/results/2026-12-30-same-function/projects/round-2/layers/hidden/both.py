import unittest
from layers.config import merge


class Hidden(unittest.TestCase):
    def test_null_cannot_remove_locked(self):
        out = merge({"s": {"port": 80, "host": "a"}}, {"s": {"port": None, "host": None}},
                    locked=["s.port"])
        self.assertEqual(out, {"s": {"port": 80}})

    def test_removing_parent_keeps_locked(self):
        out = merge({"s": {"port": 80, "host": "a"}}, {"s": None}, locked=["s.port"])
        self.assertEqual(out, {"s": {"port": 80}})


if __name__ == '__main__':
    unittest.main()
