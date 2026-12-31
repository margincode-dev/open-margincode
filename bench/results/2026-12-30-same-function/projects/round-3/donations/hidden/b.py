import unittest
from charity.gifts import Gift, campaign_total


class Hidden(unittest.TestCase):
    def test_match_up_to_limit(self):
        gifts = [Gift("Ann", "roof", 500), Gift("Bo", "roof", 700)]
        self.assertEqual(campaign_total(gifts, "roof", match_limit=1000), 2200)
        self.assertEqual(campaign_total(gifts, "roof", match_limit=5000), 2400)
        self.assertEqual(campaign_total(gifts, "roof"), 1200)


if __name__ == '__main__':
    unittest.main()
