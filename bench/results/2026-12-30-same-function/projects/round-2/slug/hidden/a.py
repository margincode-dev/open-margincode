import unittest
from blog.slug import slugify


class Hidden(unittest.TestCase):
    def test_suffix(self):
        self.assertEqual(slugify("Hello", {"hello"}), "hello-2")
        self.assertEqual(slugify("Hello", {"hello", "hello-2"}), "hello-3")

    def test_free(self):
        self.assertEqual(slugify("Hello", {"other"}), "hello")

    def test_after_reserved(self):
        self.assertEqual(slugify("Feed", {"feed-post"}), "feed-post-2")


if __name__ == '__main__':
    unittest.main()
