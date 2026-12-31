import unittest
from datetime import date
from billing.invoice import Entry, Invoice, Line, amount_due


def inv(**kw):
    return Invoice("A-1", date(2025, 1, 1), date(2025, 1, 15),
                   lines=[Line("work", 1, 10050)], **kw)


class Hidden(unittest.TestCase):
    def test_fee_on_balance_after_credit(self):
        i = inv(credits=[Entry(5050, date(2025, 1, 5))])
        self.assertEqual(amount_due(i, date(2025, 3, 1)), 5100)

    def test_credit_settles_so_no_fee(self):
        i = inv(credits=[Entry(10050, date(2025, 1, 5))])
        self.assertEqual(amount_due(i, date(2025, 3, 1)), 0)


if __name__ == '__main__':
    unittest.main()
