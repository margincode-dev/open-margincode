import unittest
from charity.gifts import Gift, campaign_total


class Hidden(unittest.TestCase):
    def test_reclaim_is_not_matched(self):
        gifts = [Gift("Ann", "roof", 1000, declared=True)]
        self.assertEqual(campaign_total(gifts, "roof", match_limit=5000), 2250)

    def test_limit_applies_to_gifts(self):
        gifts = [Gift("Ann", "roof", 1000, declared=True)]
        self.assertEqual(campaign_total(gifts, "roof", match_limit=600), 1850)


if __name__ == '__main__':
    unittest.main()
