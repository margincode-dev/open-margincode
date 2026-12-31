import unittest
from glossary.linker import link_terms

TERMS = {"cache": "cache", "hash": "hash"}


class Hidden(unittest.TestCase):
    def test_code_does_not_use_up_the_link(self):
        self.assertEqual(link_terms("`cache` then cache then cache", TERMS),
                         "`cache` then [cache](#cache) then cache")


if __name__ == '__main__':
    unittest.main()
