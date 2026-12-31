import unittest
from courier.rounds import Parcel, plan_rounds


class Hidden(unittest.TestCase):
    def test_whole_address_goes_early(self):
        parcels = [Parcel("p1", "Ash", 1, 2), Parcel("p2", "Elm", 3, 2), Parcel("p3", "Elm", 3, 2, True)]
        got = plan_rounds(parcels, 10)
        self.assertEqual(len(got), 1)
        self.assertEqual(set(got[0][:2]), {"p2", "p3"})
        self.assertEqual(got[0][2], "p1")

    def test_urgent_address_stays_together_across_rounds(self):
        parcels = [Parcel("p1", "Ash", 1, 5), Parcel("p2", "Elm", 3, 4), Parcel("p3", "Elm", 3, 4, True)]
        got = plan_rounds(parcels, 10)
        self.assertEqual([sorted(r) for r in got], [["p2", "p3"], ["p1"]])


if __name__ == '__main__':
    unittest.main()
