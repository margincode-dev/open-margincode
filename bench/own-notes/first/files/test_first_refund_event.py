from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.ledger import Ledger
from tallyho.pricing import quote_order
from tallyho.workflow import Workflow


def test_1():
    o = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-CA"))
    o.add(Product("MUG-1", "Blue mug", Money.of("12.50"), "kitchen"), 2)
    wf = Workflow(Ledger())
    wf.place(o, date(2026, 1, 2))
    total = quote_order(o, today=date(2026, 1, 2)).total
    events = [p for e, p in wf.bus.history if e == "order.invoiced"]
    assert events == [{"id": "o1", "amount_minor": total.minor, "currency": "USD"}]
