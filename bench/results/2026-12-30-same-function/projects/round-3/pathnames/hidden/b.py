import unittest
from tidy.names import clean_name, plan_renames


class Tests(unittest.TestCase):
    def test_long_stem_cut(self):
        self.assertEqual(clean_name("a" * 50 + ".txt"), "a" * 32 + ".txt")

    def test_no_trailing_hyphen_after_cut(self):
        self.assertEqual(clean_name("a" * 31 + " bcd.txt"), "a" * 31 + ".txt")


if __name__ == "__main__":
    unittest.main()
