"""Retrying flaky network calls."""

import time

RETRY_STATUSES = {429, 500, 502, 503, 504}


class HttpError(Exception):
    """A response the server marked as failed."""

    def __init__(self, status, retry_after=None):
        super().__init__(f"HTTP {status}")
        self.status = status
        self.retry_after = retry_after


class GaveUp(Exception):
    """Every attempt failed."""

    def __init__(self, attempts, last):
        super().__init__(f"gave up after {attempts} attempts: {last}")
        self.attempts = attempts
        self.last = last


def is_transient(error):
    """Whether trying again has any chance of helping."""
    if isinstance(error, HttpError):
        return error.status in RETRY_STATUSES
    return isinstance(error, (ConnectionError, TimeoutError))


def call_with_retry(func, attempts=3, delay=1.0, sleep=time.sleep, max_delay=30.0):
    """Call `func` until it succeeds, waiting `delay` seconds between tries.

    Errors that are not transient are raised at once.
    """
    if attempts < 1:
        raise ValueError("attempts must be at least 1")
    for attempt in range(1, attempts + 1):
        try:
            return func()
        except Exception as error:
            if not is_transient(error):
                raise
            if attempt == attempts:
                raise GaveUp(attempts, error) from error
            wait = getattr(error, "retry_after", None)
            if wait is None:
                wait = min(delay * 2 ** (attempt - 1), max_delay)
            sleep(wait)


def retrying(attempts=3, delay=1.0):
    """Decorator form of `call_with_retry` for functions without arguments."""

    def wrap(func):
        def inner():
            return call_with_retry(func, attempts=attempts, delay=delay)

        inner.__name__ = func.__name__
        return inner

    return wrap


def describe(error):
    """A short line for the log."""
    kind = "transient" if is_transient(error) else "permanent"
    return f"{kind}: {type(error).__name__}: {error}"
