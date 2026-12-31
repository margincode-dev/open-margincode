import unittest
from logs.lines import Entry, format_entry


def entry(message):
    return Entry('10:00', 'info', 'web', message)


class Hidden(unittest.TestCase):
    def test_mask_before_measuring(self):
        full = "10:00 INFO web: token=*** ok"
        out = format_entry(entry("token=abcdefghijklmnopqrstuvwxyz ok"), max_length=len(full))
        self.assertEqual(out, full)

    def test_cut_line_holds_no_secret(self):
        out = format_entry(entry("password=hunter2hunter2 and more text"), max_length=32)
        self.assertEqual(out, "10:00 INFO web: password=*** ...")


if __name__ == '__main__':
    unittest.main()
