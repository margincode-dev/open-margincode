import unittest
from notices.wrap import wrap


class Hidden(unittest.TestCase):
    def test_splits_long_word(self):
        self.assertEqual(wrap("hi abcdefghij k", 5), ["hi", "abcd-", "efgh-", "ij k"])

    def test_exact_fit_not_split(self):
        self.assertEqual(wrap("abcde fg", 5), ["abcde", "fg"])


if __name__ == '__main__':
    unittest.main()
