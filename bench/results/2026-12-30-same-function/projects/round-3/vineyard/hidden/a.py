import unittest
from harvest.batches import Batch, batch_payment


def batch(brix, damaged=0):
    return Batch('Ana', 'merlot', 101800, 1, brix, damaged)


class Hidden(unittest.TestCase):
    def test_premium_at_24(self):
        self.assertEqual(batch_payment(batch(24.0), 101), 10908)

    def test_none_below_24(self):
        self.assertEqual(batch_payment(batch(23.9), 101), 10100)


if __name__ == '__main__':
    unittest.main()
