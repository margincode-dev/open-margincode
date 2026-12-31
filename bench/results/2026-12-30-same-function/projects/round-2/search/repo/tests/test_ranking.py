import unittest
from datetime import date

from helpsearch.ranking import Article, rank, words


class RankTest(unittest.TestCase):
    def test_title_outweighs_body(self):
        a = Article("Billing", "nothing here", date(2025, 1, 1))
        b = Article("Other", "billing billing", date(2025, 1, 1))
        c = Article("Unrelated", "text", date(2025, 1, 1))
        self.assertEqual(rank([c, b, a], "billing"), [a, b])

    def test_words(self):
        self.assertEqual(words("Sign-in, NOW"), ["sign", "in", "now"])
