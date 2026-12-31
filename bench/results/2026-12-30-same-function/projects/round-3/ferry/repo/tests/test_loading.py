import unittest

from deck.loading import Deck, Vehicle, manifest, plan_loading


class LoadingTest(unittest.TestCase):
    def test_shorter_vehicle_still_boards(self):
        queue = [Vehicle("A", 400, 1000), Vehicle("B", 600, 1000), Vehicle("C", 300, 900)]
        boarded, waiting = plan_loading(Deck(800, 10000), queue)
        self.assertEqual([v.plate for v in boarded], ["A", "C"])
        self.assertEqual([v.plate for v in waiting], ["B"])

    def test_manifest(self):
        self.assertEqual(manifest(Deck(500, 5000), [Vehicle("A", 400, 1000)]), "BOARD A")
