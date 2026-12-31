import unittest
from glossary.linker import link_terms

TERMS = {"cache": "cache", "hash": "hash"}


class Hidden(unittest.TestCase):
    def test_first_only(self):
        self.assertEqual(link_terms("Cache hash cache HASH", TERMS),
                         "[Cache](#cache) [hash](#hash) cache HASH")

    def test_each_call_starts_afresh(self):
        link_terms("cache", TERMS)
        self.assertEqual(link_terms("cache", TERMS), "[cache](#cache)")


if __name__ == '__main__':
    unittest.main()
