import unittest
from subtitles.cues import split_line


class Hidden(unittest.TestCase):
    def test_both_in_one_text(self):
        self.assertEqual(split_line("we sat on the extraordinarily", 10),
                         ["we sat", "on the", "extraordi-", "narily"])

    def test_remainder_obeys_small_words(self):
        self.assertEqual(split_line("abcdefghij to the sea", 8),
                         ["abcdefg-", "hij", "to", "the sea"])


if __name__ == '__main__':
    unittest.main()
