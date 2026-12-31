import unittest
from datetime import date
from helpsearch.ranking import Article, rank

TODAY = date(2025, 6, 30)
OLD = date(2024, 1, 1)


def titles(articles, query, **kw):
    return [a.title for a in rank(articles, query, **kw)]


class Hidden(unittest.TestCase):
    def test_boost_covers_phrase_bonus(self):
        docs = [Article("Aaa", "reset password " * 7, OLD),
                Article("Reset password", "", date(2025, 6, 1))]
        # (6 + 5) raised by half is 16, against 14
        self.assertEqual(titles(docs, "reset password", today=TODAY), ["Reset password", "Aaa"])


if __name__ == '__main__':
    unittest.main()
