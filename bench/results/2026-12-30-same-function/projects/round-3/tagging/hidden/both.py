import unittest

from tagging.suggest import Photo, Vocabulary, suggest_tags


def tags(caption, vocabulary, **kw):
    return suggest_tags(Photo("x.jpg", caption), vocabulary, **kw)

class Hidden(unittest.TestCase):
    def test_parents_of_canonical_tag(self):
        v = Vocabulary({"dog"}, {"puppy": "dog"}, {"dog": "pet", "puppy": "young"})
        self.assertEqual(tags("a puppy", v), ["dog", "pet"])


if __name__ == '__main__':
    unittest.main()
