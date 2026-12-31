import unittest
from tidy.names import clean_name, plan_renames


class Tests(unittest.TestCase):
    def test_limit_counts_plain_letters(self):
        self.assertEqual(clean_name("é" * 40 + ".txt"), "e" * 32 + ".txt")

    def test_accented_words_cut(self):
        self.assertEqual(clean_name("Été " * 12 + ".md"), "-".join(["ete"] * 8) + ".md")


if __name__ == "__main__":
    unittest.main()
