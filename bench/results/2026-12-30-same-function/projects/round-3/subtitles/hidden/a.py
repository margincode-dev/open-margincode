import unittest
from subtitles.cues import split_line


class Hidden(unittest.TestCase):
    def test_small_word_moves_down(self):
        self.assertEqual(split_line("look at The moon", 9), ["look", "at", "The moon"])

    def test_stays_when_it_would_not_fit(self):
        self.assertEqual(split_line("go to wonderland", 10), ["go to", "wonderland"])

    def test_single_word_line_kept(self):
        self.assertEqual(split_line("the elephants", 9), ["the", "elephants"])


if __name__ == '__main__':
    unittest.main()
