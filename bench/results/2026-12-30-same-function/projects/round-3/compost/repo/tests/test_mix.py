import unittest

from compost.mix import batch_ratio, moisture, total_weight


class MixTest(unittest.TestCase):
    def test_single_material(self):
        self.assertEqual(batch_ratio([("straw", 10)]), 75.0)

    def test_weight_and_moisture(self):
        parts = [("straw", 5), ("grass clippings", 5)]
        self.assertEqual(total_weight(parts), 10)
        self.assertAlmostEqual(moisture(parts), 0.435)

    def test_empty_batch(self):
        with self.assertRaises(ValueError):
            batch_ratio([])
