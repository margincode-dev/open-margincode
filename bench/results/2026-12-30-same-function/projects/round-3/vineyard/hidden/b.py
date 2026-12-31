import unittest
from harvest.batches import Batch, batch_payment


def batch(brix, damaged=0):
    return Batch('Ana', 'merlot', 101800, 1, brix, damaged)


class Hidden(unittest.TestCase):
    def test_damaged_not_paid(self):
        self.assertEqual(batch_payment(batch(22.0, 10000), 150), 13500)

    def test_all_damaged(self):
        self.assertEqual(batch_payment(batch(22.0, 200000), 150), 0)


if __name__ == '__main__':
    unittest.main()
