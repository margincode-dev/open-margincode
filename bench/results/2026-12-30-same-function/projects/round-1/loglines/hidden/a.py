import unittest
from logs.lines import Entry, format_entry


def entry(message):
    return Entry('10:00', 'info', 'web', message)


class Hidden(unittest.TestCase):
    def test_masks_each_kind(self):
        self.assertEqual(format_entry(entry("password=hunter2 token=ab.c api_key=Z9 user=bo")),
                         "10:00 INFO web: password=*** token=*** api_key=*** user=bo")

    def test_across_lines(self):
        self.assertEqual(format_entry(entry("token=abc\nnext")), "10:00 INFO web: token=*** next")


if __name__ == '__main__':
    unittest.main()
