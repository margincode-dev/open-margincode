import unittest
from datetime import date

from billing.invoice import Entry, Invoice, Line, amount_due, due_date, format_cents


class AmountDueTest(unittest.TestCase):
    def test_lines_minus_payments(self):
        inv = Invoice("A-1", date(2025, 1, 1), date(2025, 1, 15),
                      lines=[Line("work", 2, 500)], payments=[Entry(300, date(2025, 1, 2))])
        self.assertEqual(amount_due(inv, date(2025, 1, 10)), 700)

    def test_helpers(self):
        self.assertEqual(due_date(date(2025, 1, 1)), date(2025, 1, 15))
        self.assertEqual(format_cents(1205), "12.05")
