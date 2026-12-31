import unittest
from notices.wrap import wrap


class Hidden(unittest.TestCase):
    def test_pieces_respect_indent(self):
        self.assertEqual(wrap("hi abcdefghij", 6, indent="  "),
                         ["hi", "  abc-", "  def-", "  ghij"])

    def test_long_first_word(self):
        self.assertEqual(wrap("abcdefghij", 6, indent="  "), ["abcde-", "  fgh-", "  ij"])


if __name__ == '__main__':
    unittest.main()
