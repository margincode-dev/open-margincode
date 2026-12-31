import unittest
from shipping.labels import Parcel, label_lines


class Hidden(unittest.TestCase):
    def test_customs_after_country(self):
        p = Parcel("Jo", "Elm 1", "ab1", "Bern", "ch", 500, " tea ", 1250)
        self.assertEqual(label_lines(p)[3:], ["CH", "CUSTOMS: tea, EUR 12.50", "0.5 kg"])

    def test_no_customs_at_home(self):
        p = Parcel("Jo", "Elm 1", "ab1", "Ede", "nl", 500, "tea", 1250)
        self.assertEqual(label_lines(p), ["Jo", "Elm 1", "AB1 EDE", "0.5 kg"])


if __name__ == '__main__':
    unittest.main()
