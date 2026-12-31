import unittest
from datetime import date
from billing.invoice import Entry, Invoice, Line, amount_due


def inv(**kw):
    return Invoice("A-1", date(2025, 1, 1), date(2025, 1, 15),
                   lines=[Line("work", 1, 10050)], **kw)


class Hidden(unittest.TestCase):
    def test_fee_after_30_days(self):
        self.assertEqual(amount_due(inv(), date(2025, 2, 15)), 10251)

    def test_no_fee_at_30_days(self):
        self.assertEqual(amount_due(inv(), date(2025, 2, 14)), 10050)

    def test_fee_on_outstanding_only(self):
        i = inv(payments=[Entry(5050, date(2025, 1, 5))])
        self.assertEqual(amount_due(i, date(2025, 3, 1)), 5100)


if __name__ == '__main__':
    unittest.main()
