import unittest
from newsdesk.headlines import Headline, choose_headline


class Hidden(unittest.TestCase):
    def test_banned_word(self):
        options = [Headline('Shock! Rates rise', 200, 90), Headline('Rates rise', 200, 10)]
        self.assertEqual(choose_headline(options, ['shock']), 'Rates rise')

    def test_whole_words_only(self):
        options = [Headline('Shocking day', 200, 90)]
        self.assertEqual(choose_headline(options, ['SHOCK']), 'Shocking day')

    def test_all_banned(self):
        self.assertIsNone(choose_headline([Headline('Shock', 200, 9)], ['shock']))


if __name__ == '__main__':
    unittest.main()
