import unittest

from notices.wrap import banner, fill, wrap


class WrapTest(unittest.TestCase):
    def test_wraps_greedily(self):
        self.assertEqual(wrap("one two three four", 9), ["one two", "three", "four"])

    def test_fill_and_banner(self):
        self.assertEqual(fill("a b\n\nc", 10), "a b\n\nc")
        self.assertEqual(banner("Hi", 6), "  Hi\n======")
