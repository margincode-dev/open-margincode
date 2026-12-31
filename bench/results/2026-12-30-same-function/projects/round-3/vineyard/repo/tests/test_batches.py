import unittest

from harvest.batches import Batch, batch_payment, net_weight


class BatchTest(unittest.TestCase):
    def test_crates_not_paid(self):
        batch = Batch("Ana", "merlot", 103600, 2, 22.0)
        self.assertEqual(net_weight(batch), 100000)
        self.assertEqual(batch_payment(batch, 150), 15000)

    def test_negative_price(self):
        with self.assertRaises(ValueError):
            batch_payment(Batch("Ana", "merlot", 5000, 1, 22.0), -1)
