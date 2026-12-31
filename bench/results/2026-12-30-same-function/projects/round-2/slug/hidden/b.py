import unittest
from blog.slug import slugify


class Hidden(unittest.TestCase):
    def test_cut(self):
        self.assertEqual(slugify("alpha bravo charlie", max_length=9), "alpha-bra")

    def test_no_trailing_hyphen(self):
        self.assertEqual(slugify("alpha bravo", max_length=8), "alpha-br")
        self.assertEqual(slugify("abcdefg hij", max_length=8), "abcdefg")

    def test_no_limit(self):
        self.assertEqual(slugify("alpha bravo charlie"), "alpha-bravo-charlie")


if __name__ == '__main__':
    unittest.main()
