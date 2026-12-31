import unittest
from blog.slug import slugify


class Hidden(unittest.TestCase):
    def test_suffix_fits(self):
        out = slugify("alpha bravo", {"alpha-bra"}, max_length=9)
        self.assertEqual(out, "alpha-b-2")

    def test_no_double_hyphen(self):
        out = slugify("alpha bravo", {"alpha-br"}, max_length=8)
        self.assertEqual(out, "alpha-2")


if __name__ == '__main__':
    unittest.main()
