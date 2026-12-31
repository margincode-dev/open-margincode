import unittest

from newsdesk.headlines import Headline, choose_headline, front_page


class HeadlineTest(unittest.TestCase):
    def test_best_click_rate(self):
        options = [Headline("Rain due", 200, 10), Headline("Storm coming", 200, 30)]
        self.assertEqual(choose_headline(options), "Storm coming")

    def test_empty(self):
        self.assertIsNone(choose_headline([]))
        self.assertEqual(front_page({"weather": []}), {})
