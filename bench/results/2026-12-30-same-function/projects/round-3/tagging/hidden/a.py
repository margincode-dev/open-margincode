import unittest

from tagging.suggest import Photo, Vocabulary, suggest_tags


def tags(caption, vocabulary, **kw):
    return suggest_tags(Photo("x.jpg", caption), vocabulary, **kw)

class Hidden(unittest.TestCase):
    def test_synonym_becomes_canonical(self):
        v = Vocabulary({"dog", "beach"}, {"puppy": "dog"})
        self.assertEqual(tags("Puppy, beach and dog", v), ["dog", "beach"])

    def test_unknown_target_ignored(self):
        v = Vocabulary({"dog"}, {"kitten": "cat"})
        self.assertEqual(tags("kitten dog", v), ["dog"])


if __name__ == '__main__':
    unittest.main()
