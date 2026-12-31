import unittest

from barcode.codes import complete, is_valid, rejected


class CodesTest(unittest.TestCase):
    def test_valid_and_invalid(self):
        self.assertTrue(is_valid("4006381333931"))
        self.assertFalse(is_valid("4006381333932"))

    def test_complete(self):
        self.assertEqual(complete("400638133393"), "4006381333931")

    def test_rejected(self):
        self.assertEqual(rejected(["4006381333931", "123"]), ["123"])
