import unittest

from subtitles.cues import Cue, render, split_line


class CueTest(unittest.TestCase):
    def test_breaks_at_spaces(self):
        self.assertEqual(split_line("we will be back soon", 10), ["we will be", "back soon"])

    def test_render(self):
        out = render([Cue(0, 1500, "hello")])
        self.assertEqual(out, "1\n00:00:00,000 --> 00:00:01,500\nhello\n")
