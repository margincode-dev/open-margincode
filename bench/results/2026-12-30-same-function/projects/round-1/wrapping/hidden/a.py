import unittest
from notices.wrap import wrap


class Hidden(unittest.TestCase):
    def test_hanging_indent(self):
        self.assertEqual(wrap("one two three four", 9, indent="  "),
                         ["one two", "  three", "  four"])

    def test_indent_counts(self):
        self.assertEqual(wrap("aaaa bbbb cc dd", 9, indent="> "),
                         ["aaaa bbbb", "> cc dd"])
        self.assertEqual(wrap("aaaa bbbb cccc ddd", 9, indent="> "),
                         ["aaaa bbbb", "> cccc", "> ddd"])


if __name__ == '__main__':
    unittest.main()
