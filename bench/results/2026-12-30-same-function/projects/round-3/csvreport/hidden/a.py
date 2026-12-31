import unittest
from csvreport.table import format_row


class Hidden(unittest.TestCase):
    def test_numbers_right(self):
        self.assertEqual(format_row([7, 2.5, "x"], [3, 4, 2]), "  7 |  2.5 | x")

    def test_others_left(self):
        self.assertEqual(format_row(["12", True, None, "z"], [4, 5, 2, 1]), "12   | True  |    | z")


if __name__ == '__main__':
    unittest.main()
