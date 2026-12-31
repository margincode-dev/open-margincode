import unittest
from barcode.codes import is_valid


class Hidden(unittest.TestCase):
    def test_ean8_with_separators(self):
        self.assertTrue(is_valid("9638 5074"))
        self.assertTrue(is_valid("9638-5074"))
        self.assertFalse(is_valid("9638-5075"))


if __name__ == '__main__':
    unittest.main()
