import unittest
from glossary.linker import link_terms

TERMS = {"cache": "cache", "hash": "hash"}


class Hidden(unittest.TestCase):
    def test_code_left_alone(self):
        self.assertEqual(link_terms("`cache` and hash in `a hash`", TERMS),
                         "`cache` and [hash](#hash) in `a hash`")


if __name__ == '__main__':
    unittest.main()
