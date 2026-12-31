import unittest
from newsdesk.headlines import Headline, choose_headline


class Hidden(unittest.TestCase):
    def test_thin_sample_ignored(self):
        options = [Headline('one', 100, 5), Headline('two', 99, 90)]
        self.assertEqual(choose_headline(options), 'one')

    def test_fallback_to_first(self):
        options = [Headline('one', 10, 0), Headline('two', 20, 10)]
        self.assertEqual(choose_headline(options), 'one')
        self.assertIsNone(choose_headline([]))


if __name__ == '__main__':
    unittest.main()
