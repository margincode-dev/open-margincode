import unittest
from mail.subject import Notice, subject_for


class Hidden(unittest.TestCase):
    def test_limit_includes_tag(self):
        out = subject_for(Notice("confirmed", "F12", item="x" * 80, urgent=True))
        self.assertEqual(out, "[Action needed] Your order F12 is confirmed: " + "x" * 14 + "…")
        self.assertEqual(len(out), 60)


if __name__ == '__main__':
    unittest.main()
