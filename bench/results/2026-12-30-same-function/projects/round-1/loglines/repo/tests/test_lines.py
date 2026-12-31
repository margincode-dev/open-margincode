import unittest

from logs.lines import Entry, count_by_level, format_all, format_entry


class FormatTest(unittest.TestCase):
    def test_format(self):
        entry = Entry("10:00", "info", "web", "started\nok")
        self.assertEqual(format_entry(entry), "10:00 INFO web: started ok")

    def test_filter_and_count(self):
        entries = [Entry("1", "debug", "a", "x"), Entry("2", "error", "b", "y")]
        self.assertEqual(format_all(entries, "warning"), "2 ERROR b: y")
        self.assertEqual(count_by_level(entries), {"debug": 1, "error": 1})
