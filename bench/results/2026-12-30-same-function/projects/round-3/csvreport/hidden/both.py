import unittest
from csvreport.table import format_row


class Hidden(unittest.TestCase):
    def test_aligned_and_marked(self):
        self.assertEqual(format_row(["abcdefg", 5, 98765], [4, 3, 3]), "abc~ |   5 | ###")


if __name__ == '__main__':
    unittest.main()
