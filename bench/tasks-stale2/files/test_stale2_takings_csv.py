from datetime import date

from tallyho.ledger import Ledger
from tallyho.pricing import quote_order
from tallyho.report.csv_export import takings_to_csv


def test_takings_are_positive_amounts(order):
    ledger = Ledger()
    ledger.record_sale(date(2026, 1, 2), "o1", quote_order(order, today=date(2026, 1, 2)))
    assert takings_to_csv(ledger) == "sales,tax,cash\n45.00,1.81,46.81\n"


def test_takings_add_up_over_sales(order):
    ledger = Ledger()
    q = quote_order(order, today=date(2026, 1, 2))
    ledger.record_sale(date(2026, 1, 2), "o1", q)
    ledger.record_sale(date(2026, 1, 3), "o2", q)
    assert takings_to_csv(ledger) == "sales,tax,cash\n90.00,3.62,93.62\n"
