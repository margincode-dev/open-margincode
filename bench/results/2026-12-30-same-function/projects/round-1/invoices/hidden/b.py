import unittest
from datetime import date
from billing.invoice import Entry, Invoice, Line, amount_due


def inv(**kw):
    return Invoice("A-1", date(2025, 1, 1), date(2025, 1, 15),
                   lines=[Line("work", 1, 10050)], **kw)


class Hidden(unittest.TestCase):
    def test_credit_reduces(self):
        i = inv(credits=[Entry(1000, date(2025, 1, 5))])
        self.assertEqual(amount_due(i, date(2025, 1, 10)), 9050)

    def test_future_credit_ignored_and_floor(self):
        i = inv(credits=[Entry(20000, date(2025, 1, 12))])
        self.assertEqual(amount_due(i, date(2025, 1, 10)), 10050)
        self.assertEqual(amount_due(i, date(2025, 1, 12)), 0)


if __name__ == '__main__':
    unittest.main()
