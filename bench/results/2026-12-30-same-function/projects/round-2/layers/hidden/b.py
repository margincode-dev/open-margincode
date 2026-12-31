import unittest
from layers.config import merge


class Hidden(unittest.TestCase):
    def test_locked(self):
        base = {"s": {"port": 80, "host": "a"}, "t": {"u": 1}}
        out = merge(base, {"s": {"port": 1, "host": "b"}, "t": {"u": 2, "v": 3}},
                    locked=["s.port", "t"])
        self.assertEqual(out, {"s": {"port": 80, "host": "b"}, "t": {"u": 1}})

    def test_absent_locked_is_not_added(self):
        self.assertEqual(merge({}, {"k": 1, "j": 2}, locked={"k"}), {"j": 2})
        self.assertEqual(merge({}, {"s": {"port": 1, "host": "b"}}, locked=["s.port"]),
                         {"s": {"host": "b"}})

    def test_parent_cannot_be_replaced(self):
        base = {"s": {"port": 80}}
        self.assertEqual(merge(base, {"s": 5}, locked=["s.port"]), base)


if __name__ == '__main__':
    unittest.main()
