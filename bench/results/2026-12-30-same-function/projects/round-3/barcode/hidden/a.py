import unittest
from barcode.codes import is_valid


class Hidden(unittest.TestCase):
    def test_separators(self):
        self.assertTrue(is_valid("4 006381-333931"))
        self.assertFalse(is_valid("4-006381-333932"))

    def test_other_characters(self):
        self.assertFalse(is_valid("4.006381.333931"))
        self.assertFalse(is_valid("400638133393A"))
        self.assertFalse(is_valid(" - "))


if __name__ == '__main__':
    unittest.main()
