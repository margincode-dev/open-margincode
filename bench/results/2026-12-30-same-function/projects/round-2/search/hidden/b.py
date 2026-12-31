import unittest
from datetime import date
from helpsearch.ranking import Article, rank

TODAY = date(2025, 6, 30)
OLD = date(2024, 1, 1)


def titles(articles, query, **kw):
    return [a.title for a in rank(articles, query, **kw)]


class Hidden(unittest.TestCase):
    def test_phrase_bonus(self):
        docs = [Article("Reset: your password", "reset password " * 3, OLD),
                Article("Password reset", "", OLD),
                Article("Reset password", "", OLD)]
        self.assertEqual(titles(docs, "reset password"),
                         ["Reset: your password", "Reset password", "Password reset"])

    def test_bonus_beats_body(self):
        docs = [Article("Aaa", "reset password " * 5, OLD), Article("Reset password", "", OLD)]
        self.assertEqual(titles(docs, "reset password"), ["Reset password", "Aaa"])


if __name__ == '__main__':
    unittest.main()
