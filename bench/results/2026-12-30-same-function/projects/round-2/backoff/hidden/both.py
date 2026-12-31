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
    def test_server_wait_not_capped(self):
        waits = []
        call_with_retry(failing(HttpError(429, 90)), sleep=waits.append, max_delay=10.0)
        self.assertEqual(waits, [90])

    def test_schedule_counts_attempts(self):
        waits = []
        errors = (HttpError(503), HttpError(429, 90), HttpError(503))
        call_with_retry(failing(*errors), attempts=4, sleep=waits.append)
        self.assertEqual(waits, [1.0, 90, 4.0])


if __name__ == '__main__':
    unittest.main()
