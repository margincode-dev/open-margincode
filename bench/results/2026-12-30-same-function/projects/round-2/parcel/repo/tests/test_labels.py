import unittest

from shipping.labels import Parcel, format_weight, label_lines


class LabelTest(unittest.TestCase):
    def test_home_label(self):
        p = Parcel("Jo", "Elm 1", "1234 ab", "Ede", "NL", 1200)
        self.assertEqual(label_lines(p), ["Jo", "Elm 1", "1234 AB EDE", "1.2 kg"])

    def test_weight_rounds_up(self):
        self.assertEqual(format_weight(1201), "1.3 kg")
