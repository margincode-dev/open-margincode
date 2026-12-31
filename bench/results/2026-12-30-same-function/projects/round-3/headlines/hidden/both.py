import unittest
from newsdesk.headlines import Headline, choose_headline


class Hidden(unittest.TestCase):
    def test_fallback_skips_banned(self):
        options = [Headline('Shock news', 10, 1), Headline('Calm news', 10, 1)]
        self.assertEqual(choose_headline(options, ['shock']), 'Calm news')

    def test_banned_tested_and_thin_allowed(self):
        options = [Headline('Calm', 10, 1), Headline('Shock', 500, 400), Headline('Plain', 100, 2)]
        self.assertEqual(choose_headline(options, ['shock']), 'Plain')

    def test_all_banned(self):
        self.assertIsNone(choose_headline([Headline('Shock', 10, 0)], ['shock']))


if __name__ == '__main__':
    unittest.main()
