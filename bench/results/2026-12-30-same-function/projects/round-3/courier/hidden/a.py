import unittest
from courier.rounds import Parcel, plan_rounds


class Hidden(unittest.TestCase):
    def test_express_first(self):
        parcels = [Parcel("p1", "Ash", 1, 2), Parcel("p2", "Elm", 1, 2, True), Parcel("p3", "Bay", 1, 2, True)]
        self.assertEqual(plan_rounds(parcels, 10), [["p3", "p2", "p1"]])

    def test_express_fills_first_round(self):
        parcels = [Parcel("p1", "Ash", 1, 6), Parcel("p2", "Elm", 1, 6, True)]
        self.assertEqual(plan_rounds(parcels, 10), [["p2"], ["p1"]])


if __name__ == '__main__':
    unittest.main()
