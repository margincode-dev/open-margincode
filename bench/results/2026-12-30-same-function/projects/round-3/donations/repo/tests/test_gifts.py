import unittest

from charity.gifts import Gift, campaign_total, parse_gift, pounds


class GiftTest(unittest.TestCase):
    def test_total_skips_refunds_and_others(self):
        gifts = [Gift("Ann", "roof", 500), Gift("Bo", "roof", 700, refunded=True),
                 Gift("Cy", "bus", 900)]
        self.assertEqual(campaign_total(gifts, "roof"), 500)

    def test_parse_and_render(self):
        self.assertEqual(parse_gift(["Ann", "roof", "12.5", "yes"]).pence, 1250)
        self.assertEqual(pounds(123405), "£1,234.05")
