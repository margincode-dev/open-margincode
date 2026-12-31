import unittest
from harvest.batches import Batch, batch_payment


def batch(brix, damaged=0):
    return Batch('Ana', 'merlot', 101800, 1, brix, damaged)


class Hidden(unittest.TestCase):
    def test_premium_on_sound_fruit(self):
        self.assertEqual(batch_payment(batch(25.0, 10000), 150), 14580)


if __name__ == '__main__':
    unittest.main()
