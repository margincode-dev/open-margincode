import unittest
from logs.lines import Entry, format_entry


def entry(message):
    return Entry('10:00', 'info', 'web', message)


class Hidden(unittest.TestCase):
    def test_cuts_long_line(self):
        out = format_entry(entry("abcdefghijklmnop"), max_length=20)
        self.assertEqual(out, "10:00 INFO web: a...")

    def test_exact_length_kept(self):
        full = "10:00 INFO web: hello"
        self.assertEqual(format_entry(entry("hello"), max_length=len(full)), full)
        self.assertEqual(format_entry(entry("hello")), full)


if __name__ == '__main__':
    unittest.main()
