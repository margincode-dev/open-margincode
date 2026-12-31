import unittest
from courier.rounds import Parcel, plan_rounds


class Hidden(unittest.TestCase):
    def test_address_not_split(self):
        parcels = [Parcel("p1", "Ash", 1, 6), Parcel("p2", "Elm", 3, 3), Parcel("p3", "elm", 3, 3)]
        self.assertEqual(plan_rounds(parcels, 10), [["p1"], ["p2", "p3"]])

    def test_address_too_heavy(self):
        parcels = [Parcel("p7", "Elm", 3, 6), Parcel("p8", "Elm", 3, 6)]
        with self.assertRaisesRegex(ValueError, "p7.*p8"):
            plan_rounds(parcels, 10)


if __name__ == '__main__':
    unittest.main()
