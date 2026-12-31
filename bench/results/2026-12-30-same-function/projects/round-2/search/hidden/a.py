import unittest
from datetime import date
from helpsearch.ranking import Article, rank

TODAY = date(2025, 6, 30)
OLD = date(2024, 1, 1)


def titles(articles, query, **kw):
    return [a.title for a in rank(articles, query, **kw)]


class Hidden(unittest.TestCase):
    def test_recent_boost(self):
        docs = [Article("Aaa", "tax tax tax tax tax", OLD),
                Article("Bbb", "tax tax tax tax", date(2025, 5, 31))]
        self.assertEqual(titles(docs, "tax", today=TODAY), ["Bbb", "Aaa"])
        self.assertEqual(titles(docs, "tax"), ["Aaa", "Bbb"])

    def test_31_days_is_old(self):
        docs = [Article("Aaa", "tax tax tax tax tax", OLD),
                Article("Bbb", "tax tax tax tax", date(2025, 5, 30))]
        self.assertEqual(titles(docs, "tax", today=TODAY), ["Aaa", "Bbb"])


if __name__ == '__main__':
    unittest.main()
