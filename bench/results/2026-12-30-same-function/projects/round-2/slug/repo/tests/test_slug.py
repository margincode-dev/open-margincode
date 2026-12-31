import unittest

from blog.slug import is_slug, post_url, slugify


class SlugTest(unittest.TestCase):
    def test_basic(self):
        self.assertEqual(slugify("Café: what's new?"), "cafe-whats-new")

    def test_reserved_and_empty(self):
        self.assertEqual(slugify("Feed"), "feed-post")
        self.assertEqual(slugify("!!!"), "post")

    def test_url(self):
        self.assertEqual(post_url("https://x.test/", 2025, "Hi"), "https://x.test/2025/hi")
        self.assertTrue(is_slug("a-b"))
