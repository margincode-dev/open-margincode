import unittest

from glossary.linker import link_terms, load_glossary, unused_terms


class LinkerTest(unittest.TestCase):
    def test_links_whole_words(self):
        terms = load_glossary(["Cache: a store", "Hash: a digest"])
        self.assertEqual(link_terms("A Cache, not caches.", terms),
                         "A [Cache](#cache), not caches.")

    def test_unused(self):
        self.assertEqual(unused_terms(["a hash"], {"hash": "hash", "cache": "cache"}), ["cache"])
