import unittest

from tagging.suggest import Photo, Vocabulary, suggest_tags


class SuggestTest(unittest.TestCase):
    def test_caption_words(self):
        vocabulary = Vocabulary({"beach", "dog"})
        photo = Photo("a.jpg", "Dog on the beach, dog asleep", iso=3200)
        self.assertEqual(suggest_tags(photo, vocabulary), ["dog", "beach", "low-light"])
