import unittest
from netcall.retry import GaveUp, HttpError, call_with_retry


def failing(*errors):
    queue = list(errors)

    def func():
        if queue:
            raise queue.pop(0)
        return "ok"

    return func


class Hidden(unittest.TestCase):
    def test_doubles(self):
        waits = []
        call_with_retry(failing(*[TimeoutError()] * 3), attempts=4, sleep=waits.append)
        self.assertEqual(waits, [1.0, 2.0, 4.0])

    def test_capped(self):
        waits = []
        call_with_retry(failing(*[TimeoutError()] * 3), attempts=4, delay=20.0, sleep=waits.append)
        self.assertEqual(waits, [20.0, 30.0, 30.0])

    def test_custom_cap(self):
        waits = []
        with self.assertRaises(GaveUp):
            call_with_retry(failing(*[TimeoutError()] * 3), sleep=waits.append, max_delay=1.5)
        self.assertEqual(waits, [1.0, 1.5])


if __name__ == '__main__':
    unittest.main()
