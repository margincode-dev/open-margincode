import unittest
from barcode.codes import is_valid


class Hidden(unittest.TestCase):
    def test_ean8(self):
        self.assertTrue(is_valid("96385074"))
        self.assertFalse(is_valid("96385075"))

    def test_other_lengths(self):
        self.assertFalse(is_valid("9638507"))
        self.assertFalse(is_valid("036000291452"))
        self.assertTrue(is_valid("4006381333931"))


if __name__ == '__main__':
    unittest.main()
