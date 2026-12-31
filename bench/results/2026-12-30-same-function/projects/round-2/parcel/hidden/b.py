import unittest
from shipping.labels import Parcel, label_lines


class Hidden(unittest.TestCase):
    def test_long_name_wraps(self):
        p = Parcel("Maximiliana Theodora van der Berg", "Elm 1", "ab1", "Ede", "nl", 500)
        self.assertEqual(label_lines(p),
                         ["Maximiliana Theodora van der", "Berg", "Elm 1", "AB1 EDE", "0.5 kg"])

    def test_long_street_wraps(self):
        p = Parcel("Jo", "Burgemeester van Alphenstraat 112", "ab1", "Ede", "nl", 500)
        self.assertEqual(label_lines(p)[1:3], ["Burgemeester van Alphenstraat", "112"])


if __name__ == '__main__':
    unittest.main()
