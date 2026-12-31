import unittest
from mail.subject import Notice, subject_for


class Hidden(unittest.TestCase):
    def test_cut(self):
        out = subject_for(Notice("confirmed", "F12", item="x" * 80))
        self.assertEqual(out, "Your order F12 is confirmed: " + "x" * 30 + "…")

    def test_trailing_space_removed(self):
        out = subject_for(Notice("confirmed", "F12", item="x" * 29 + " yyyy"))
        self.assertEqual(out, "Your order F12 is confirmed: " + "x" * 29 + "…")

    def test_exactly_60_kept(self):
        out = subject_for(Notice("confirmed", "F12", item="x" * 31))
        self.assertEqual(out, "Your order F12 is confirmed: " + "x" * 31)


if __name__ == '__main__':
    unittest.main()
