import unittest
from subtitles.cues import split_line


class Hidden(unittest.TestCase):
    def test_long_word_cut(self):
        self.assertEqual(split_line("so incomprehensible now", 8),
                         ["so", "incompr-", "ehensib-", "le now"])

    def test_long_first_word(self):
        self.assertEqual(split_line("abcdefgh", 5), ["abcd-", "efgh"])


if __name__ == '__main__':
    unittest.main()
