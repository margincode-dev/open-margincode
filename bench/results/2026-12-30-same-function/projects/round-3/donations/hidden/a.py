import unittest
from charity.gifts import Gift, campaign_total


class Hidden(unittest.TestCase):
    def test_reclaim_rounded_per_gift(self):
        gifts = [Gift("Ann", "roof", 103, declared=True), Gift("Bo", "roof", 103, declared=True),
                 Gift("Cy", "roof", 100), Gift("Di", "roof", 400, declared=True, refunded=True)]
        self.assertEqual(campaign_total(gifts, "roof"), 356)


if __name__ == '__main__':
    unittest.main()
