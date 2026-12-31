import unittest
from shipping.labels import Parcel, label_lines


class Hidden(unittest.TestCase):
    def test_customs_line_wraps(self):
        p = Parcel("Jo", "Elm 1", "ab1", "Bern", "ch", 500, "hand painted ceramic mugs", 1250)
        self.assertEqual(label_lines(p)[3:],
                         ["CH", "CUSTOMS: hand painted ceramic", "mugs, EUR 12.50", "0.5 kg"])


if __name__ == '__main__':
    unittest.main()
