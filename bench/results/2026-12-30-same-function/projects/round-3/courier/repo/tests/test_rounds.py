import unittest

from courier.rounds import Parcel, manifest, plan_rounds


class RoundsTest(unittest.TestCase):
    def test_splits_by_weight(self):
        parcels = [Parcel("p1", "Elm", 2, 6), Parcel("p2", "Ash", 1, 6)]
        self.assertEqual(plan_rounds(parcels, 10), [["p2"], ["p1"]])

    def test_sheet(self):
        self.assertEqual(manifest([Parcel("p1", "Elm", 2, 3)], 10), "Round 1 (3 kg): p1")
