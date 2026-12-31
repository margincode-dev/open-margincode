import unittest

from netcall.retry import GaveUp, HttpError, call_with_retry


class RetryTest(unittest.TestCase):
    def test_success(self):
        self.assertEqual(call_with_retry(lambda: 5), 5)

    def test_gives_up(self):
        def down():
            raise ConnectionError("down")

        with self.assertRaises(GaveUp):
            call_with_retry(down, sleep=lambda s: None)

    def test_permanent_raised_at_once(self):
        def missing():
            raise HttpError(404)

        with self.assertRaises(HttpError):
            call_with_retry(missing, sleep=lambda s: None)
