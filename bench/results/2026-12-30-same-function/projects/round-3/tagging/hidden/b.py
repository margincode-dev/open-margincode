import unittest

from tagging.suggest import Photo, Vocabulary, suggest_tags


def tags(caption, vocabulary, **kw):
    return suggest_tags(Photo("x.jpg", caption), vocabulary, **kw)

class Hidden(unittest.TestCase):
    def test_chain_added(self):
        v = Vocabulary({"dog", "beach"}, parents={"dog": "pet", "pet": "animal"})
        self.assertEqual(tags("dog beach", v), ["dog", "pet", "animal", "beach"])

    def test_no_repeats_and_limit(self):
        v = Vocabulary({"dog", "cat"}, parents={"dog": "pet", "cat": "pet"})
        self.assertEqual(tags("dog cat", v), ["dog", "pet", "cat"])
        self.assertEqual(tags("dog cat", v, limit=2), ["dog", "pet"])


if __name__ == '__main__':
    unittest.main()
