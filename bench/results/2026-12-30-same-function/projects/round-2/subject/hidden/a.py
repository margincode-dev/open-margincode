import unittest
from mail.subject import Notice, subject_for


class Hidden(unittest.TestCase):
    def test_tag(self):
        notice = Notice("delayed", "F12", first_name="ana", urgent=True)
        self.assertEqual(subject_for(notice),
                         "[Action needed] Ana, your order F12 is running late")

    def test_no_tag(self):
        self.assertEqual(subject_for(Notice("delayed", "F12")),
                         "Your order F12 is running late")


if __name__ == '__main__':
    unittest.main()
