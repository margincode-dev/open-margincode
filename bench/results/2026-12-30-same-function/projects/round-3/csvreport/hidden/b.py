import unittest
from csvreport.table import format_row


class Hidden(unittest.TestCase):
    def test_text_marked(self):
        self.assertEqual(format_row(["abcdefg", "ok"], [4, 2]), "abc~ | ok")

    def test_number_hashed(self):
        self.assertEqual(format_row([123456, 3.14159, "a"], [4, 3, 1]), "#### | ### | a")

    def test_exact_fit(self):
        self.assertEqual(format_row(["abcd", 1234], [4, 4]), "abcd | 1234")


if __name__ == '__main__':
    unittest.main()
