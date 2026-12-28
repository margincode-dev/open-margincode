from datetime import date

from tallyho import Customer, Money, Order, Product
from tallyho.ledger import Ledger
from tallyho.pricing import quote_order


def _voided():
    o = Order("o1", Customer("c1", "Alice", "alice@example.com", "US-CA"))
    o.add(Product("MUG-1", "Blue mug", Money.of("12.50"), "kitchen"), 2)
    led, q = Ledger(), quote_order(o, today=date(2026, 1, 2))
    led.record_sale(date(2026, 1, 2), "o1", q)
    led.record_void(date(2026, 1, 3), "o1", q)
    return led


def test_1():
    led = _voided()
    assert all(m.minor == 0 for m in led.balances().values())


def test_2():
    void = [e for e in _voided().entries if e.on == date(2026, 1, 3)]
    assert {e.memo for e in void} == {"void o1"}
    assert {e.account for e in void} == {"cash", "revenue", "tax_payable"}
