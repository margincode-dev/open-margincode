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
    def test_uses_retry_after(self):
        waits = []
        out = call_with_retry(failing(HttpError(429, 7)), sleep=waits.append)
        self.assertEqual((out, waits), ("ok", [7]))

    def test_without_it(self):
        waits = []
        call_with_retry(failing(HttpError(503)), sleep=waits.append)
        self.assertEqual(waits, [1.0])


if __name__ == '__main__':
    unittest.main()
