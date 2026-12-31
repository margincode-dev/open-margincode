import unittest

from mail.subject import Notice, subject_for


class SubjectTest(unittest.TestCase):
    def test_plain(self):
        self.assertEqual(subject_for(Notice("shipped", "F12")), "Your order F12 is on its way")

    def test_name_and_item(self):
        notice = Notice("confirmed", "F12", first_name="ana", item="Oak  stool")
        self.assertEqual(subject_for(notice), "Ana, your order F12 is confirmed: Oak stool")

    def test_unknown_kind(self):
        with self.assertRaises(ValueError):
            subject_for(Notice("lost", "F12"))
